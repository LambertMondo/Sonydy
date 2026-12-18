//! Une mesure RMS des basses toutes les 40 ms, commune au halo et à la forme d’onde.
use std::{path::Path, process::Command};

const HZ: usize = 25;
const BLOCK: usize = 800 / HZ;

pub struct Envelope(Box<[u8]>);

impl Envelope {
    pub fn level_at(&self, seconds: f64) -> f32 {
        let index = (seconds * HZ as f64).floor() as usize;
        self.0.get(index).copied().unwrap_or_default() as f32 / 100.
    }

    pub fn bar(&self, index: usize, count: usize) -> f32 {
        (self.0[index * self.0.len() / count] as f32 / 100.).powf(0.74)
    }
}

// Coefficients de la maquette à 60 Hz, adaptés à l’intervalle réel entre deux rendus.
pub fn smooth(previous: f32, target: f32, elapsed: f32) -> f32 {
    let retention: f32 = if target > previous { 0.45 } else { 0.86 };
    target + (previous - target) * retention.powf(elapsed * 60.)
}

pub fn analyze(path: &Path, duration: f64) -> Option<Envelope> {
    if !(0.1..=1200.).contains(&duration) || !path.is_file() {
        return None;
    }
    let result = Command::new("ffmpeg")
        .args(["-nostdin", "-v", "quiet", "-threads", "1", "-i"])
        .arg(path)
        .args([
            "-t",
            "1200",
            "-map",
            "0:a:0",
            "-ac",
            "1",
            "-af",
            "lowpass=f=145",
            "-ar",
            "800",
            "-f",
            "f32le",
            "pipe:1",
        ])
        .output()
        .ok()?;
    if !result.status.success() {
        return None;
    }
    envelope(&result.stdout)
}

fn envelope(pcm: &[u8]) -> Option<Envelope> {
    let rms: Vec<f32> = pcm
        .chunks_exact(4 * BLOCK)
        .map(|chunk| {
            let sum = chunk
                .chunks_exact(4)
                .map(|s| {
                    let v = f32::from_le_bytes(s.try_into().unwrap());
                    v * v
                })
                .sum::<f32>();
            (sum / BLOCK as f32).sqrt()
        })
        .collect();
    if rms.is_empty() {
        return None;
    }
    // Percentile 98 avec interpolation linéaire, comme numpy.percentile dans prepare.py.
    let mut sorted = rms.clone();
    sorted.sort_unstable_by(f32::total_cmp);
    let rank = (sorted.len() - 1) as f64 * 0.98;
    let lo = sorted[rank.floor() as usize] as f64;
    let hi = sorted[rank.ceil() as usize] as f64;
    let reference = (lo + rank.fract() * (hi - lo)).max(0.001);
    let levels = rms
        .into_iter()
        .map(|v| ((100. * v) as f64 / reference).min(100.) as u8)
        .collect();
    Some(Envelope(levels))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn waveform_and_halo_share_timed_bass_samples() {
        assert!(envelope(&[]).is_none());
        let pcm: Vec<_> = [0f32, 0.5, 1., 1.]
            .into_iter()
            .flat_map(|v| v.to_le_bytes().repeat(BLOCK))
            .collect();
        let data = envelope(&pcm).unwrap();
        assert_eq!(data.level_at(0.039), 0.);
        assert_eq!(data.level_at(0.040), 0.5);
        assert_eq!(data.level_at(0.16), 0.);
        assert_eq!(data.bar(0, 2), 0.);
        assert_eq!(data.bar(1, 2), 1.);
        assert_eq!(data.bar(1, 4), 0.5f32.powf(0.74));
        assert_eq!(envelope(&[0; 4 * BLOCK]).unwrap().level_at(0.), 0.);
    }
    #[test]
    fn isolated_peak_does_not_flatten_the_track() {
        let mut pcm = 0.25f32.to_le_bytes().repeat(BLOCK * 100);
        pcm.extend(1f32.to_le_bytes().repeat(BLOCK));
        assert_eq!(envelope(&pcm).unwrap().level_at(0.), 1.);
    }
    #[test]
    fn pulse_matches_web_attack_and_release() {
        assert!((smooth(0., 1., 1. / 60.) - 0.55).abs() < 0.0001);
        assert!((smooth(1., 0., 1. / 30.) - 0.86 * 0.86).abs() < 0.0001);
    }
}
