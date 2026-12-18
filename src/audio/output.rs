use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, Stream};
use ringbuf::traits::Consumer;
use ringbuf::HeapCons;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;

pub struct OutputShared {
    pub is_playing: AtomicBool,
    pub output_failed: AtomicBool,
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
            output_failed: AtomicBool::new(false),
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
            .ok_or_else(|| anyhow!(crate::i18n::tr("Aucun périphérique de sortie audio disponible", "No audio output device available")))?;

        let device_name = device
            .description()
            .ok()
            .map(|d| d.name().to_string())
            .unwrap_or_else(|| crate::i18n::tr("Sortie système par défaut", "System default").to_string());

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
                return Err(anyhow!(crate::tf!("Format de sortie matérielle non géré : {other:?}", "Unsupported device output format · {other:?}")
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

/// Analyseur temps réel strictement calibré sur la bande sous-basses / kick (`35–135 Hz`,
/// pente 24 dB/octave) avec normalisation adaptative de crête — identique au comportement
/// de la vidéo showcase (ignore les voix, guitares et aigus, réagit uniquement aux basses).
pub struct SubBassDetector {
    hp_coeff: f32,
    lp_alpha: f32,
    hp_prev_in: f32,
    hp_state: f32,
    lp1: f32,
    lp2: f32,
    lp3: f32,
    lp4: f32,
    peak_ref: f32,
    env: f32,
}

impl SubBassDetector {
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate.max(8_000) as f32;
        // Passe-haut 32 Hz (supprime le DC et les infrasons)
        let rc_hp = 1.0 / (std::f32::consts::TAU * 32.0);
        let dt = 1.0 / sr;
        let hp_coeff = (rc_hp / (rc_hp + dt)).clamp(0.90, 0.999);
        // Passe-bas 4 pôles en cascade (24 dB/oct) avec fc effective ~135 Hz
        // Pour N=4 étages identiques : f_stage = f_eff / sqrt(2^(1/4) - 1) ≈ 135 / 0.435 ≈ 310 Hz
        let rc_lp = 1.0 / (std::f32::consts::TAU * 310.0);
        let lp_alpha = (dt / (rc_lp + dt)).clamp(0.005, 0.45);
        Self {
            hp_coeff,
            lp_alpha,
            hp_prev_in: 0.0,
            hp_state: 0.0,
            lp1: 0.0,
            lp2: 0.0,
            lp3: 0.0,
            lp4: 0.0,
            peak_ref: 0.18,
            env: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.hp_prev_in = 0.0;
        self.hp_state = 0.0;
        self.lp1 = 0.0;
        self.lp2 = 0.0;
        self.lp3 = 0.0;
        self.lp4 = 0.0;
        self.peak_ref = 0.18;
        self.env = 0.0;
    }

    #[inline]
    pub fn filter_sample(&mut self, mono: f32) -> f32 {
        let hp = self.hp_coeff * (self.hp_state + mono - self.hp_prev_in);
        self.hp_prev_in = mono;
        self.hp_state = hp;

        let a = self.lp_alpha;
        self.lp1 += a * (hp - self.lp1);
        self.lp2 += a * (self.lp1 - self.lp2);
        self.lp3 += a * (self.lp2 - self.lp3);
        self.lp4 += a * (self.lp3 - self.lp4);
        self.lp4
    }

    /// Met à jour l'enveloppe à partir de la somme des carrés filtrés sur un bloc audio.
    pub fn finish_block(&mut self, bass_sq_sum: f32, frames: u64, muted: bool) -> f32 {
        if muted || frames == 0 {
            self.env *= 0.78;
            return self.env;
        }
        let bass_rms = (bass_sq_sum / frames as f32).sqrt();
        // Suivi adaptatif du niveau de basses du morceau (équivalent temps réel de p98.5)
        if bass_rms > self.peak_ref {
            self.peak_ref += (bass_rms - self.peak_ref) * 0.10;
        } else {
            self.peak_ref = (self.peak_ref * 0.9975).max(0.08);
        }
        let norm = (bass_rms / self.peak_ref.max(0.08)).clamp(0.0, 1.15);
        // Courbe de contraste douce : calme sous les basses faibles, ressort proprement les kicks
        let shaped = ((norm - 0.18).max(0.0) / 0.88).powf(1.35).clamp(0.0, 1.0);
        let coeff = if shaped > self.env { 0.58 } else { 0.15 };
        self.env += (shaped - self.env) * coeff;
        self.env.clamp(0.0, 1.0)
    }

    pub fn decay_paused(&mut self) -> f32 {
        self.env *= 0.75;
        if self.env < 0.002 {
            self.env = 0.0;
        }
        self.env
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
    let error_shared = Arc::clone(&shared);
    let err_fn = move |err: cpal::Error| {
        match err.kind() {
            cpal::ErrorKind::DeviceChanged => return,
            cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied => {}
            _ => error_shared.output_failed.store(true, Ordering::Release),
        }
        log::error!("Erreur du flux audio CPAL : {err}");
    };
    let ch = out_channels.max(1);
    let mut detector = SubBassDetector::new(config.sample_rate);

    let stream = device.build_output_stream(
        *config,
        move |data: &mut [T], _| {
            if shared.flush_requested.swap(false, Ordering::AcqRel) {
                consumer.clear();
                detector.reset();
                shared
                    .beat_energy_bits
                    .store(0.0f32.to_bits(), Ordering::Relaxed);
            }

            if !shared.is_playing.load(Ordering::Acquire) {
                for sample in data.iter_mut() {
                    *sample = T::EQUILIBRIUM;
                }
                let next = detector.decay_paused();
                shared
                    .beat_energy_bits
                    .store(next.to_bits(), Ordering::Relaxed);
                return;
            }

            let muted = shared.muted.load(Ordering::Relaxed);
            let gain = shared.gain();
            let mut frames_consumed: u64 = 0;
            let mut bass_sq: f32 = 0.0;

            for frame in data.chunks_mut(ch) {
                let left = consumer.try_pop();
                let right = consumer.try_pop();
                match (left, right) {
                    (Some(l), Some(r)) => {
                        frames_consumed += 1;
                        let sub = detector.filter_sample((l + r) * 0.5);
                        bass_sq += sub * sub;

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
                let env = detector.finish_block(bass_sq, frames_consumed, muted);
                shared
                    .beat_energy_bits
                    .store(env.to_bits(), Ordering::Relaxed);
            }
        },
        err_fn,
        None,
    )?;

    Ok(stream)
}
