use crate::audio::decoder::SymphoniaSource;
use crate::audio::{format_label_for_path, is_supported_audio_file};
use crate::library::artwork::{cache_artwork_bytes, find_folder_artwork};
use crate::models::Track;
use crate::storage::Database;
use anyhow::Result;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::tag::{Accessor, ItemKey};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;

#[derive(Debug, Default, Clone)]
pub struct ScanReport {
    pub scanned: usize,
    pub added_or_updated: usize,
    pub removed: usize,
    pub errors: usize,
}

fn file_mtime_secs(path: &Path) -> i64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn parse_year_str(s: &str) -> Option<u32> {
    let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.len() >= 4 {
        digits[..4].parse::<u32>().ok()
    } else {
        None
    }
}

pub fn scan_track_file(path: &Path) -> Result<Track> {
    let mtime = file_mtime_secs(path);
    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Titre inconnu")
        .to_string();
    let fallback_album = path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .unwrap_or("Album inconnu")
        .to_string();

    let mut title = fallback_title;
    let mut artist = "Artiste inconnu".to_string();
    let mut album = fallback_album;
    let mut album_artist: Option<String> = None;
    let mut track_number: Option<u32> = None;
    let mut disc_number: Option<u32> = None;
    let mut year: Option<u32> = None;
    let mut genre: Option<String> = None;
    let mut duration_secs: f64 = 0.0;
    let mut sample_rate: Option<u32> = None;
    let mut bit_depth: Option<u32> = None;
    let mut bitrate_kbps: Option<u32> = None;
    let mut embedded_art_bytes: Option<Vec<u8>> = None;

    if let Ok(tagged) = lofty::read_from_path(path) {
        let props = tagged.properties();
        duration_secs = props.duration().as_secs_f64();
        sample_rate = props.sample_rate();
        bit_depth = props.bit_depth().map(u32::from);
        bitrate_kbps = props.audio_bitrate().or_else(|| props.overall_bitrate());

        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            if let Some(v) = tag.title()
                && !v.trim().is_empty()
            {
                title = v.trim().to_string();
            }
            if let Some(v) = tag.artist()
                && !v.trim().is_empty()
            {
                artist = v.trim().to_string();
            }
            if let Some(v) = tag.album()
                && !v.trim().is_empty()
            {
                album = v.trim().to_string();
            }
            if let Some(v) = tag.get_string(ItemKey::AlbumArtist)
                && !v.trim().is_empty()
            {
                album_artist = Some(v.trim().to_string());
            }
            track_number = tag.track();
            disc_number = tag.disk();
            year = tag
                .get_string(ItemKey::RecordingDate)
                .or_else(|| tag.get_string(ItemKey::Year))
                .or_else(|| tag.get_string(ItemKey::ReleaseDate))
                .and_then(parse_year_str);
            if let Some(v) = tag.genre()
                && !v.trim().is_empty()
            {
                genre = Some(v.trim().to_string());
            }

            let pictures = tag.pictures();
            let chosen = pictures
                .iter()
                .find(|p| p.pic_type() == PictureType::CoverFront)
                .or_else(|| pictures.first());
            if let Some(pic) = chosen {
                embedded_art_bytes = Some(pic.data().to_vec());
            }
        }
    }

    // Fallback durée / fréquence via Symphonia si Lofty n'a pas extrait la durée
    if duration_secs <= 0.05
        && let Ok(src) = SymphoniaSource::open(path)
    {
        if let Some(d) = src.duration_secs() {
            duration_secs = d;
        }
        if sample_rate.is_none() {
            sample_rate = Some(src.sample_rate());
        }
    }

    let processed_art = embedded_art_bytes
        .as_deref()
        .and_then(cache_artwork_bytes)
        .or_else(|| find_folder_artwork(path));

    let (artwork_path, ambient_rgb, ambient_secondary_rgb) = match processed_art {
        Some(art) => (
            Some(art.cached_path),
            Some(art.ambient_primary),
            Some(art.ambient_secondary),
        ),
        None => (None, None, None),
    };

    Ok(Track {
        id: 0,
        path: path.to_path_buf(),
        title,
        artist,
        album,
        album_artist,
        track_number,
        disc_number,
        year,
        genre,
        duration_secs,
        format: format_label_for_path(path),
        sample_rate,
        bit_depth,
        bitrate_kbps,
        play_count: 0,
        last_played_at: None,
        is_favorite: false,
        artwork_path,
        ambient_rgb,
        ambient_secondary_rgb,
        file_mtime: mtime,
    })
}

pub fn scan_folders(folders: &[PathBuf], db: &Database) -> ScanReport {
    let mut report = ScanReport::default();
    let mut found_paths = HashSet::new();
    let mut scanned_roots = Vec::new();
    let mut protected_roots = Vec::new();

    for root in folders {
        if !root.is_dir() {
            protected_roots.push(root.as_path());
            continue;
        }
        let previously_scanned = report.scanned;
        let mut traversal_failed = false;
        for entry in WalkDir::new(root).follow_links(true) {
            let entry = match entry {
                Ok(entry) => entry,
                Err(err) => {
                    log::warn!("Parcours incomplet de {} : {err}", root.display());
                    report.errors += 1;
                    traversal_failed = true;
                    continue;
                }
            };
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.into_path();
            if !is_supported_audio_file(&path) {
                continue;
            }
            report.scanned += 1;
            found_paths.insert(path.clone());

            let mtime = file_mtime_secs(&path);
            if let Ok(Some(saved_mtime)) = db.get_track_mtime(&path)
                && saved_mtime == mtime
            {
                continue;
            }

            match scan_track_file(&path) {
                Ok(track) => {
                    if db.upsert_track(&track).is_ok() {
                        report.added_or_updated += 1;
                    } else {
                        report.errors += 1;
                    }
                }
                Err(err) => {
                    log::warn!("Impossible d'indexer {} : {err}", path.display());
                    report.errors += 1;
                }
            }
        }
        // Un point de montage peut rester visible sans ses fichiers audio après démontage.
        if traversal_failed || report.scanned == previously_scanned {
            protected_roots.push(root.as_path());
        } else {
            scanned_roots.push(root.as_path());
        }
    }

    if !scanned_roots.is_empty() {
        match db.remove_missing_under_roots(&found_paths, &scanned_roots, &protected_roots) {
            Ok(removed) => report.removed = removed,
            Err(err) => {
                log::warn!("Impossible de retirer les pistes manquantes : {err}");
                report.errors += 1;
            }
        }
    }

    log::info!(
        "Scan terminé : {} fichiers parcourus, {} ajoutés/mis à jour, {} supprimés, {} erreurs",
        report.scanned,
        report.added_or_updated,
        report.removed,
        report.errors
    );
    report
}

pub fn scan_single_files(files: &[PathBuf], db: &Database) -> ScanReport {
    let mut report = ScanReport::default();
    for path in files {
        if !path.is_file() || !is_supported_audio_file(path) {
            continue;
        }
        report.scanned += 1;
        match scan_track_file(path) {
            Ok(track) => {
                if db.upsert_track(&track).is_ok() {
                    report.added_or_updated += 1;
                } else {
                    report.errors += 1;
                }
            }
            Err(_) => {
                report.errors += 1;
            }
        }
    }
    report
}
