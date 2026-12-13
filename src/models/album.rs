use crate::models::track::{format_total_minutes, Track};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Album {
    pub key: String,
    pub title: String,
    pub artist: String,
    pub year: Option<u32>,
    pub genre: Option<String>,
    pub track_count: usize,
    pub total_duration_secs: f64,
    pub format_summary: String,
    pub artwork_path: Option<PathBuf>,
    pub ambient_rgb: Option<[u8; 3]>,
    pub ambient_secondary_rgb: Option<[u8; 3]>,
    pub track_ids: Vec<i64>,
}

impl Album {
    pub fn duration_label(&self) -> String {
        format_total_minutes(self.total_duration_secs)
    }

    pub fn build_from_tracks(tracks: &[Track]) -> Vec<Album> {
        let mut groups: BTreeMap<String, Vec<&Track>> = BTreeMap::new();
        for t in tracks {
            groups.entry(t.album_key()).or_default().push(t);
        }

        let mut albums: Vec<Album> = groups
            .into_iter()
            .map(|(key, mut group)| {
                group.sort_by(|a, b| {
                    a.disc_number
                        .unwrap_or(1)
                        .cmp(&b.disc_number.unwrap_or(1))
                        .then_with(|| {
                            a.track_number
                                .unwrap_or(u32::MAX)
                                .cmp(&b.track_number.unwrap_or(u32::MAX))
                        })
                        .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                });

                let first = group[0];
                let artwork_path = group.iter().find_map(|t| t.artwork_path.clone());
                let ambient_rgb = group.iter().find_map(|t| t.ambient_rgb);
                let ambient_secondary_rgb = group.iter().find_map(|t| t.ambient_secondary_rgb);
                let year = group.iter().find_map(|t| t.year);
                let genre = group.iter().find_map(|t| t.genre.clone());
                let total_duration_secs = group.iter().map(|t| t.duration_secs).sum();
                let format_summary = first.specs_label();
                let track_ids = group.iter().map(|t| t.id).collect();

                Album {
                    key,
                    title: first.album.clone(),
                    artist: first.effective_album_artist().to_string(),
                    year,
                    genre,
                    track_count: group.len(),
                    total_duration_secs,
                    format_summary,
                    artwork_path,
                    ambient_rgb,
                    ambient_secondary_rgb,
                    track_ids,
                }
            })
            .collect();

        albums.sort_by(|a, b| {
            a.title
                .to_lowercase()
                .cmp(&b.title.to_lowercase())
                .then_with(|| a.artist.to_lowercase().cmp(&b.artist.to_lowercase()))
        });
        albums
    }
}
