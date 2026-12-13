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
}

impl OutputShared {
    pub fn new(volume: f32) -> Self {
        Self {
            is_playing: AtomicBool::new(false),
            muted: AtomicBool::new(false),
            volume_bits: AtomicU32::new(volume.clamp(0.0, 1.0).to_bits()),
            flush_requested: AtomicBool::new(false),
            frames_played: AtomicU64::new(0),
        }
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

    let stream = device.build_output_stream(
        *config,
        move |data: &mut [T], _| {
            if shared.flush_requested.swap(false, Ordering::AcqRel) {
                consumer.clear();
            }

            if !shared.is_playing.load(Ordering::Acquire) {
                for sample in data.iter_mut() {
                    *sample = T::EQUILIBRIUM;
                }
                return;
            }

            let gain = shared.gain();
            let mut frames_consumed: u64 = 0;

            for frame in data.chunks_mut(ch) {
                let left = consumer.try_pop();
                let right = consumer.try_pop();
                match (left, right) {
                    (Some(l), Some(r)) => {
                        frames_consumed += 1;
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
            }
        },
        err_fn,
        None,
    )?;

    Ok(stream)
}
