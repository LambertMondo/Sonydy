//! Analyse hors du thread audio. Une seule enveloppe de basses par piste affichée.
use std::{path::Path, process::Command};

pub const BARS: usize = 96;

pub fn analyze(path: &Path, duration: f64) -> Option<[f32; BARS]> {
    // Limiter le coût pour les podcasts et concerts. Le curseur classique reste disponible.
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
            "400",
            "-f",
            "s16le",
            "pipe:1",
        ])
        .output()
        .ok()?;
    if !result.status.success() {
        return None;
    }
    envelope(&result.stdout)
}

fn envelope(pcm: &[u8]) -> Option<[f32; BARS]> {
    let frames = pcm.len() / 2;
    if frames < BARS {
        return None;
    }
    let mut bars = [0f32; BARS];
    for (i, s) in pcm.chunks_exact(2).enumerate() {
        let value = i16::from_le_bytes([s[0], s[1]]) as f32;
        bars[i * BARS / frames] += value * value;
    }
    let peak = bars.iter().copied().fold(1f32, f32::max);
    for value in &mut bars {
        *value = (*value / peak).sqrt()
    }
    Some(bars)
}

#[test]
fn waveform_tracks_energy_without_dividing_by_silence() {
    assert!(envelope(&[]).is_none());
    let mut pcm = [0; BARS * 4];
    assert_eq!(envelope(&pcm).unwrap(), [0.; BARS]);
    pcm[0..2].copy_from_slice(&(-1024i16).to_le_bytes());
    pcm[4..6].copy_from_slice(&512i16.to_le_bytes());
    let bars = envelope(&pcm).unwrap();
    assert_eq!(&bars[..3], &[1., 0.5, 0.]);
}
