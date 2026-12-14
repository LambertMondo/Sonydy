use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, Stream};
use ringbuf::traits::Consumer;
use ringbuf::HeapCons;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;

pub struct OutputShared {
    pub is_playing: AtomicBool,
    pub muted: AtomicBool,
    pub volume_bits: AtomicU32,
    pub flush_requested: AtomicBool,
    pub frames_played: AtomicU64,
    /// Énergie rythmique temps réel (basses ~150 Hz + RMS, [0.0 ..= 1.0]) pour le rebond pochette.
    pub beat_energy_bits: AtomicU32,
}

impl OutputShared {
    pub fn new(volume: f32) -> Self {
        Self {
            is_playing: AtomicBool::new(false),
            muted: AtomicBool::new(false),
            volume_bits: AtomicU32::new(volume.clamp(0.0, 1.0).to_bits()),
            flush_requested: AtomicBool::new(false),
            frames_played: AtomicU64::new(0),
            beat_energy_bits: AtomicU32::new(0.0f32.to_bits()),
        }
    }

    pub fn beat_energy(&self) -> f32 {
        f32::from_bits(self.beat_energy_bits.load(Ordering::Relaxed)).clamp(0.0, 1.0)
    }

    pub fn set_volume(&self, volume: f32) {
        self.volume_bits
            .store(volume.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn gain(&self) -> f32 {
        if self.muted.load(Ordering::Relaxed) {
            return 0.0;
        }
        let v = f32::from_bits(self.volume_bits.load(Ordering::Relaxed));
        // Courbe perceptive douce pour un contrôle de volume naturel
        v * v
    }
}

pub struct AudioOutput {
    _stream: Stream,
    pub sample_rate: u32,
    pub device_name: String,
}

pub fn list_output_devices() -> Vec<String> {
    let host = cpal::default_host();
    let mut names = Vec::new();
    if let Ok(devices) = host.output_devices() {
        for dev in devices {
            if let Ok(desc) = dev.description() {
                let name = desc.name().to_string();
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
    }
    names
}

impl AudioOutput {
    pub fn open(
        preferred_device: Option<&str>,
        consumer: HeapCons<f32>,
        shared: Arc<OutputShared>,
    ) -> Result<Self> {
        let host = cpal::default_host();
        let device = preferred_device
            .and_then(|wanted| {
                host.output_devices().ok().and_then(|mut devs| {
                    devs.find(|d| {
                        d.description()
                            .ok()
                            .is_some_and(|desc| desc.name() == wanted)
                    })
                })
            })
            .or_else(|| host.default_output_device())
            .ok_or_else(|| anyhow!("Aucun périphérique de sortie audio disponible"))?;

        let device_name = device
            .description()
            .ok()
            .map(|d| d.name().to_string())
            .unwrap_or_else(|| "Sortie système par défaut".to_string());

        let supported_config = device.default_output_config()?;
        let sample_format = supported_config.sample_format();
        let config: cpal::StreamConfig = supported_config.into();
        let sample_rate = config.sample_rate;
        let out_channels = config.channels as usize;

        let stream = match sample_format {
            SampleFormat::F32 => {
                build_typed_stream::<f32>(&device, &config, out_channels, consumer, shared)?
            }
            SampleFormat::I16 => {
                build_typed_stream::<i16>(&device, &config, out_channels, consumer, shared)?
            }
            SampleFormat::U16 => {
                build_typed_stream::<u16>(&device, &config, out_channels, consumer, shared)?
            }
            SampleFormat::I32 => {
                build_typed_stream::<i32>(&device, &config, out_channels, consumer, shared)?
            }
            SampleFormat::F64 => {
                build_typed_stream::<f64>(&device, &config, out_channels, consumer, shared)?
            }
            other => {
                return Err(anyhow!(
                    "Format de sortie matérielle non géré : {other:?}"
                ));
            }
        };

        stream.play()?;
        log::info!(
            "Sortie audio initialisée : {device_name} ({sample_rate} Hz, {out_channels} ch, {sample_format:?})"
        );

        Ok(Self {
            _stream: stream,
            sample_rate,
            device_name,
        })
    }
}

fn build_typed_stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    out_channels: usize,
    mut consumer: HeapCons<f32>,
    shared: Arc<OutputShared>,
) -> Result<Stream>
where
    T: SizedSample + FromSample<f32>,
{
    let err_fn = |err| log::error!("Erreur du flux audio CPAL : {err}");
    let ch = out_channels.max(1);
    // Filtre passe-bas 1 pôle (~150 Hz) + enveloppe attaque/relâchement zéro-allocation
    let lp_alpha = (950.0 / config.sample_rate.max(8000) as f32).clamp(0.005, 0.12);
    let mut lp_state: f32 = 0.0;
    let mut env_state: f32 = 0.0;

    let stream = device.build_output_stream(
        *config,
        move |data: &mut [T], _| {
            if shared.flush_requested.swap(false, Ordering::AcqRel) {
                consumer.clear();
                lp_state = 0.0;
                env_state = 0.0;
                shared
                    .beat_energy_bits
                    .store(0.0f32.to_bits(), Ordering::Relaxed);
            }

            if !shared.is_playing.load(Ordering::Acquire) {
                for sample in data.iter_mut() {
                    *sample = T::EQUILIBRIUM;
                }
                if env_state > 0.001 {
                    env_state *= 0.72;
                    shared
                        .beat_energy_bits
                        .store(env_state.to_bits(), Ordering::Relaxed);
                }
                return;
            }

            let muted = shared.muted.load(Ordering::Relaxed);
            let gain = shared.gain();
            let mut frames_consumed: u64 = 0;
            let mut bass_sq: f32 = 0.0;
            let mut full_sq: f32 = 0.0;

            for frame in data.chunks_mut(ch) {
                let left = consumer.try_pop();
                let right = consumer.try_pop();
                match (left, right) {
                    (Some(l), Some(r)) => {
                        frames_consumed += 1;
                        let mono = (l + r) * 0.5;
                        lp_state += lp_alpha * (mono - lp_state);
                        bass_sq += lp_state * lp_state;
                        full_sq += mono * mono;

                        let lg = (l * gain).clamp(-1.0, 1.0);
                        let rg = (r * gain).clamp(-1.0, 1.0);
                        if ch == 1 {
                            frame[0] = T::from_sample((lg + rg) * 0.5);
                        } else {
                            frame[0] = T::from_sample(lg);
                            frame[1] = T::from_sample(rg);
                            for extra in &mut frame[2..] {
                                *extra = T::EQUILIBRIUM;
                            }
                        }
                    }
                    _ => {
                        for s in frame.iter_mut() {
                            *s = T::EQUILIBRIUM;
                        }
                    }
                }
            }

            if frames_consumed > 0 {
                shared
                    .frames_played
                    .fetch_add(frames_consumed, Ordering::Relaxed);
                let raw = if muted {
                    0.0
                } else {
                    let inv = 1.0 / frames_consumed as f32;
                    let bass_rms = (bass_sq * inv).sqrt();
                    let full_rms = (full_sq * inv).sqrt();
                    // Accentue les transitoires de basses/kicks pour un rebond organique
                    ((bass_rms * 2.9 + full_rms * 0.85) - 0.04).clamp(0.0, 1.0)
                };
                let coeff = if raw > env_state { 0.58 } else { 0.16 };
                env_state += (raw - env_state) * coeff;
                shared
                    .beat_energy_bits
                    .store(env_state.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
            }
        },
        err_fn,
        None,
    )?;

    Ok(stream)
}
