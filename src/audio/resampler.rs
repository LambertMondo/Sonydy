use anyhow::Result;
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{
    Async, FixedAsync, PolynomialDegree, Resampler, SincInterpolationParameters,
    SincInterpolationType, WindowFunction,
};

const CHUNK_FRAMES: usize = 1024;
const STEREO_CHANNELS: usize = 2;

/// Rééchantillonneur stéréo temps réel (passthrough si src_rate == dst_rate).
pub struct StereoResampler {
    src_rate: u32,
    dst_rate: u32,
    resampler: Option<Box<dyn Resampler<f32> + Send>>,
    pending_in: Vec<f32>,
    out_scratch: Vec<f32>,
}

impl StereoResampler {
    pub fn new(src_rate: u32, dst_rate: u32, high_precision: bool) -> Result<Self> {
        if src_rate == dst_rate || src_rate == 0 || dst_rate == 0 {
            return Ok(Self {
                src_rate,
                dst_rate,
                resampler: None,
                pending_in: Vec::new(),
                out_scratch: Vec::new(),
            });
        }

        let ratio = dst_rate as f64 / src_rate as f64;
        let resampler: Box<dyn Resampler<f32> + Send> = if high_precision {
            let params = SincInterpolationParameters::new(128, WindowFunction::BlackmanHarris2)
                .oversampling_factor(128)
                .interpolation(SincInterpolationType::Cubic);
            Box::new(Async::<f32>::new_sinc(
                ratio,
                1.1,
                &params,
                CHUNK_FRAMES,
                STEREO_CHANNELS,
                FixedAsync::Input,
            )?)
        } else {
            Box::new(Async::<f32>::new_poly(
                ratio,
                1.1,
                PolynomialDegree::Cubic,
                CHUNK_FRAMES,
                STEREO_CHANNELS,
                FixedAsync::Input,
            )?)
        };

        let max_out_frames = resampler.output_frames_max().max(CHUNK_FRAMES * 4);
        Ok(Self {
            src_rate,
            dst_rate,
            resampler: Some(resampler),
            pending_in: Vec::with_capacity(CHUNK_FRAMES * STEREO_CHANNELS * 2),
            out_scratch: vec![0.0; max_out_frames * STEREO_CHANNELS],
        })
    }

    pub fn matches(&self, src_rate: u32, dst_rate: u32) -> bool {
        self.src_rate == src_rate && self.dst_rate == dst_rate
    }

    pub fn reset(&mut self) {
        self.pending_in.clear();
        if let Some(resampler) = &mut self.resampler {
            resampler.reset();
        }
    }

    /// Pousse des échantillons stéréo entrelacés et ajoute les échantillons rééchantillonnés dans `out`.
    pub fn process(&mut self, input_stereo: &[f32], out: &mut Vec<f32>) {
        let Some(resampler) = &mut self.resampler else {
            out.extend_from_slice(input_stereo);
            return;
        };

        self.pending_in.extend_from_slice(input_stereo);

        loop {
            let needed_frames = resampler.input_frames_next();
            let needed_samples = needed_frames * STEREO_CHANNELS;
            if self.pending_in.len() < needed_samples {
                break;
            }

            let out_max_frames = resampler.output_frames_max();
            let required_out = out_max_frames * STEREO_CHANNELS;
            if self.out_scratch.len() < required_out {
                self.out_scratch.resize(required_out, 0.0);
            }

            let in_slice = &self.pending_in[..needed_samples];
            let Ok(in_adapter) =
                InterleavedSlice::new(in_slice, STEREO_CHANNELS, needed_frames)
            else {
                self.pending_in.clear();
                break;
            };
            let out_cap = self.out_scratch.len() / STEREO_CHANNELS;
            let Ok(mut out_adapter) =
                InterleavedSlice::new_mut(&mut self.out_scratch, STEREO_CHANNELS, out_cap)
            else {
                break;
            };

            match resampler.process_into_buffer(&in_adapter, &mut out_adapter, None) {
                Ok((consumed_frames, produced_frames)) => {
                    let produced_samples = produced_frames * STEREO_CHANNELS;
                    out.extend_from_slice(&self.out_scratch[..produced_samples]);
                    let consumed_samples = (consumed_frames * STEREO_CHANNELS).min(self.pending_in.len());
                    self.pending_in.drain(..consumed_samples);
                }
                Err(err) => {
                    log::warn!("Erreur de rééchantillonnage Rubato : {err}");
                    self.pending_in.clear();
                    break;
                }
            }
        }
    }
}
