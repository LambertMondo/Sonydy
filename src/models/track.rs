use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: i64,
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: Option<String>,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub year: Option<u32>,
    pub genre: Option<String>,
    pub duration_secs: f64,
    pub format: String,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u32>,
    pub bitrate_kbps: Option<u32>,
    pub play_count: u64,
    pub last_played_at: Option<i64>,
    pub is_favorite: bool,
    pub artwork_path: Option<PathBuf>,
    pub ambient_rgb: Option<[u8; 3]>,
    pub ambient_secondary_rgb: Option<[u8; 3]>,
    pub file_mtime: i64,
}

impl Track {
    pub fn effective_album_artist(&self) -> &str {
        self.album_artist.as_deref().unwrap_or(&self.artist)
    }

    pub fn album_key(&self) -> String {
        format!(
            "{}::{}",
            self.album.trim().to_lowercase(),
            self.effective_album_artist().trim().to_lowercase()
        )
    }

    pub fn duration_formatted(&self) -> String {
        format_seconds(self.duration_secs)
    }

    /// Sous-titre propre sans doublon artiste/album (évite « Artiste · Artiste »).
    pub fn display_subtitle(&self, include_album: bool, sep: &str) -> String {
        let artist = self.artist.trim();
        let album = self.album.trim();
        let album_is_redundant = album.is_empty()
            || album.eq_ignore_ascii_case(artist)
            || album.eq_ignore_ascii_case("Album inconnu")
            || album.eq_ignore_ascii_case("Unknown Album")
            || album.eq_ignore_ascii_case("Single");

        let artist = crate::i18n::artist(artist);
        if !include_album || album_is_redundant {
            artist.to_string()
        } else {
            format!("{artist}{sep}{album}")
        }
    }

    pub fn specs_label(&self) -> String {
        let mut parts = vec![self.format.clone()];
        if let (Some(bits), Some(sr)) = (self.bit_depth, self.sample_rate) {
            parts.push(format!("{bits}-bit / {}", format_sample_rate(sr)));
        } else if let Some(kbps) = self.bitrate_kbps {
            if let Some(sr) = self.sample_rate {
                parts.push(format!("{kbps} kbps / {}", format_sample_rate(sr)));
            } else {
                parts.push(format!("{kbps} kbps"));
            }
        } else if let Some(sr) = self.sample_rate {
            parts.push(format_sample_rate(sr));
        }
        parts.join(" · ")
    }
}

pub fn format_sample_rate(hz: u32) -> String {
    if hz % 1000 == 0 {
        format!("{} kHz", hz / 1000)
    } else {
        format!("{:.1} kHz", hz as f64 / 1000.0)
    }
}

pub fn format_seconds(secs: f64) -> String {
    let total = secs.max(0.0).floor() as u64;
    let hours = total / 3600;
    let mins = (total % 3600) / 60;
    let s = total % 60;
    if hours > 0 {
        format!("{hours}:{mins:02}:{s:02}")
    } else {
        format!("{mins:02}:{s:02}")
    }
}

pub fn format_total_minutes(total_secs: f64) -> String {
    let total_mins = (total_secs / 60.0).round() as u64;
    if total_mins >= 60 {
        let h = total_mins / 60;
        let m = total_mins % 60;
        format!("{h} h {m:02} min")
    } else {
        format!("{total_mins} min")
    }
}
