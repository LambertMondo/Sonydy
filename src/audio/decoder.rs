use anyhow::{anyhow, Context, Result};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::OnceLock;
use symphonia_core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia_core::codecs::registry::CodecRegistry;
use symphonia_core::codecs::CodecParameters;
use symphonia_core::common::Tier;
use symphonia_core::errors::Error as SymphoniaError;
use symphonia_core::formats::probe::Hint;
use symphonia_core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia_core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia_core::meta::MetadataOptions;
use symphonia_core::units::Time;
use symphonia_opus::OpusDecoder;

static CODEC_REGISTRY: OnceLock<CodecRegistry> = OnceLock::new();

pub fn codec_registry() -> &'static CodecRegistry {
    CODEC_REGISTRY.get_or_init(|| {
        let mut registry = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut registry);
        // Décodeur Opus 100% Rust pur (RFC 6716 / 7845 / 8251)
        registry.register_audio_decoder_at_tier::<OpusDecoder>(Tier::Fallback);
        registry
    })
}

pub enum DecodedSource {
    Symphonia(SymphoniaSource),
    Ffmpeg(FfmpegSource),
}

impl DecodedSource {
    /// Ouvre n'importe quel fichier audio : essaie Symphonia + Opus en pur Rust,
    /// puis bascule automatiquement sur FFmpeg pour les formats rares (WMA, APE, DSD, etc.).
    pub fn open(path: &Path, target_sample_rate: u32) -> Result<Self> {
        match SymphoniaSource::open(path) {
            Ok(src) => Ok(Self::Symphonia(src)),
            Err(symphonia_err) => {
                log::info!(
                    "Symphonia n'a pas pu ouvrir {} ({symphonia_err}), tentative via fallback FFmpeg",
                    path.display()
                );
                let ff = FfmpegSource::open(path, target_sample_rate, 0.0).with_context(|| {
                    crate::tf!("Format audio non décodable (Symphonia: {symphonia_err}; fallback FFmpeg indisponible)", "Unsupported audio format (Symphonia reported {symphonia_err}, FFmpeg unavailable)"
                    )
                })?;
                Ok(Self::Ffmpeg(ff))
            }
        }
    }

    pub fn sample_rate(&self) -> u32 {
        match self {
            Self::Symphonia(s) => s.sample_rate,
            Self::Ffmpeg(f) => f.sample_rate,
        }
    }

    pub fn duration_secs(&self) -> Option<f64> {
        match self {
            Self::Symphonia(s) => s.duration_secs,
            Self::Ffmpeg(_) => None,
        }
    }

    /// Décode le prochain paquet en échantillons stéréo f32 entrelacés.
    /// Retourne `Ok(true)` si des échantillons ont été produits, `Ok(false)` en fin de fichier.
    pub fn next_stereo_samples(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        match self {
            Self::Symphonia(s) => s.next_stereo_samples(out),
            Self::Ffmpeg(f) => f.next_stereo_samples(out),
        }
    }

    pub fn seek(&mut self, seconds: f64) -> Result<f64> {
        match self {
            Self::Symphonia(s) => s.seek(seconds),
            Self::Ffmpeg(f) => f.seek(seconds),
        }
    }
}

pub struct SymphoniaSource {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    sample_rate: u32,
    duration_secs: Option<f64>,
    raw_scratch: Vec<f32>,
}

impl SymphoniaSource {
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn duration_secs(&self) -> Option<f64> {
        self.duration_secs
    }

    pub fn open(path: &Path) -> Result<Self> {
        let file = File::open(path)
            .with_context(|| crate::tf!("Impossible d'ouvrir le fichier {}", "Could not open {}", path.display()))?;
        let mss = MediaSourceStream::new(Box::new(file), MediaSourceStreamOptions::default());

        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }

        let format = symphonia::default::get_probe()
            .probe(
                &hint,
                mss,
                FormatOptions::default(),
                MetadataOptions::default(),
            )
            .map_err(|e| anyhow!(crate::tf!("Conteneur non reconnu par Symphonia : {e}", "Symphonia could not identify this container · {e}")))?;

        let track = format
            .default_track(TrackType::Audio)
            .ok_or_else(|| anyhow!(crate::i18n::tr("Aucune piste audio détectée dans le fichier", "No audio track found in this file")))?;

        let track_id = track.id;
        let audio_params = match &track.codec_params {
            Some(CodecParameters::Audio(params)) => params.clone(),
            _ => return Err(anyhow!(crate::i18n::tr("Paramètres de codec audio absents", "Missing audio codec parameters"))),
        };

        let sample_rate = audio_params.sample_rate.unwrap_or(44_100);
        let duration_secs = track
            .time_base
            .zip(track.duration)
            .and_then(|(tb, dur)| tb.calc_duration(dur))
            .map(|t| t.as_secs_f64())
            .or_else(|| {
                track
                    .num_frames
                    .map(|n| n as f64 / sample_rate.max(1) as f64)
            });

        let decoder = codec_registry()
            .make_audio_decoder(&audio_params, &AudioDecoderOptions::default())
            .map_err(|e| anyhow!(crate::tf!("Codec audio non supporté : {e}", "Unsupported audio codec · {e}")))?;

        Ok(Self {
            format,
            decoder,
            track_id,
            sample_rate,
            duration_secs,
            raw_scratch: Vec::with_capacity(8192),
        })
    }

    pub fn next_stereo_samples(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        out.clear();
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => return Ok(false),
                Err(SymphoniaError::IoError(err))
                    if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(false);
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(err) => return Err(anyhow!(crate::tf!("Erreur de lecture paquet audio : {err}", "Could not read audio packet · {err}"))),
            };

            if packet.track_id != self.track_id {
                continue;
            }

            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    if decoded.frames() == 0 {
                        continue;
                    }
                    let spec = decoded.spec();
                    self.sample_rate = spec.rate();
                    let channels = spec.channels().count().max(1);

                    self.raw_scratch.clear();
                    decoded.copy_to_vec_interleaved(&mut self.raw_scratch);
                    downmix_to_stereo(&self.raw_scratch, channels, out);
                    if !out.is_empty() {
                        return Ok(true);
                    }
                }
                Err(SymphoniaError::DecodeError(msg)) => {
                    log::debug!("Paquet audio ignoré ({msg})");
                    continue;
                }
                Err(SymphoniaError::IoError(_)) => continue,
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(err) => return Err(anyhow!(crate::tf!("Erreur de décodage audio : {err}", "Could not decode audio · {err}"))),
            }
        }
    }

    pub fn seek(&mut self, seconds: f64) -> Result<f64> {
        let clamped = seconds.max(0.0);
        let time = Time::try_from_secs_f64(clamped).unwrap_or_default();
        let seeked = self
            .format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time,
                    track_id: Some(self.track_id),
                },
            )
            .or_else(|_| {
                self.format.seek(
                    SeekMode::Coarse,
                    SeekTo::Time {
                        time,
                        track_id: Some(self.track_id),
                    },
                )
            })
            .map_err(|e| anyhow!(crate::tf!("Impossible de déplacer la tête de lecture : {e}", "Could not seek · {e}")))?;

        self.decoder.reset();

        if let Some(track) = self.format.tracks().iter().find(|t| t.id == self.track_id)
            && let Some(tb) = track.time_base
            && let Some(actual) = tb.calc_time(seeked.actual_ts)
        {
            return Ok(actual.as_secs_f64());
        }
        Ok(clamped)
    }
}

pub struct FfmpegSource {
    path: PathBuf,
    sample_rate: u32,
    child: Child,
    stdout: ChildStdout,
    byte_buf: Vec<u8>,
}

impl FfmpegSource {
    pub fn open(path: &Path, target_rate: u32, start_secs: f64) -> Result<Self> {
        let sample_rate = target_rate.max(8_000);
        let mut cmd = Command::new("ffmpeg");
        cmd.arg("-v").arg("error");
        if start_secs > 0.05 {
            cmd.arg("-ss").arg(format!("{start_secs:.3}"));
        }
        cmd.arg("-i")
            .arg(path)
            .arg("-vn")
            .arg("-f")
            .arg("f32le")
            .arg("-ac")
            .arg("2")
            .arg("-ar")
            .arg(sample_rate.to_string())
            .arg("pipe:1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        let mut child = cmd
            .spawn()
            .context(crate::i18n::tr("Échec du lancement de ffmpeg pour le format audio étendu", "Could not start FFmpeg for this format"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| anyhow!(crate::i18n::tr("Flux stdout ffmpeg indisponible", "FFmpeg output unavailable")))?;

        Ok(Self {
            path: path.to_path_buf(),
            sample_rate,
            child,
            stdout,
            byte_buf: vec![0u8; 4096 * 4],
        })
    }

    pub fn next_stereo_samples(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        out.clear();
        let n = self.stdout.read(&mut self.byte_buf)?;
        if n == 0 {
            return Ok(false);
        }
        let aligned = n - (n % 8); // 2 channels * 4 bytes per f32
        for chunk in self.byte_buf[..aligned].chunks_exact(4) {
            out.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }
        Ok(!out.is_empty())
    }

    pub fn seek(&mut self, seconds: f64) -> Result<f64> {
        let clamped = seconds.max(0.0);
        let _ = self.child.kill();
        let _ = self.child.wait();
        let reopened = Self::open(&self.path, self.sample_rate, clamped)?;
        *self = reopened;
        Ok(clamped)
    }
}

impl Drop for FfmpegSource {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn downmix_to_stereo(interleaved: &[f32], channels: usize, out: &mut Vec<f32>) {
    match channels {
        0 => {}
        1 => {
            out.reserve(interleaved.len() * 2);
            for &s in interleaved {
                out.push(s);
                out.push(s);
            }
        }
        2 => {
            out.extend_from_slice(interleaved);
        }
        n => {
            let frames = interleaved.len() / n;
            out.reserve(frames * 2);
            for frame in interleaved.chunks_exact(n) {
                // Prend avant gauche / avant droit (avec léger apport centre si 5.1+)
                let center = if n >= 3 { frame[2] * 0.5 } else { 0.0 };
                let l = (frame[0] + center).clamp(-1.0, 1.0);
                let r = (frame[1] + center).clamp(-1.0, 1.0);
                out.push(l);
                out.push(r);
            }
        }
    }
}
