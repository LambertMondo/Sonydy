//! Files opened by the desktop belong to the current queue, not to the library.
use super::{SonydyApp, SonydySession};
use crate::{audio::is_supported_audio_file, library::scanner::scan_track_file, models::Track};
use gpui::{Context, Window};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::mpsc::{self, Receiver},
};

#[derive(Default)]
pub(super) struct OpenFiles {
    pending: Option<Receiver<Vec<Track>>>,
    pub(super) temporary: HashMap<i64, Track>,
    last_id: i64,
}

impl SonydySession {
    pub fn open_files(&mut self, files: Vec<PathBuf>) {
        if files.is_empty() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.files.pending = Some(rx);
        // Reuse the library metadata, especially for large album selections.
        let requested: HashSet<_> = files.iter().collect();
        let mut known: HashMap<_, _> = self.tracks.iter()
            .filter(|track| requested.contains(&track.path))
            .map(|track| (track.path.clone(), track.clone()))
            .collect();
        // Tags, artwork and filesystem access can be slow on removable media.
        std::thread::spawn(move || {
            let mut seen = HashSet::new();
            let tracks = files
                .into_iter()
                .filter(|path| is_supported_audio_file(path) && path.is_file())
                .filter(|path| seen.insert(path.clone()))
                .filter_map(|path| known.remove(&path).or_else(|| scan_track_file(&path).ok()))
                .collect();
            let _ = tx.send(tracks);
        });
    }

    fn play_files(&mut self, tracks: Vec<Track>) {
        self.files.temporary.clear();
        let mut queue = Vec::with_capacity(tracks.len());
        for mut track in tracks {
            if self.track_index.contains_key(&track.id) {
                queue.push(track.id);
            } else {
                // SQLite assigns positive IDs. Never reuse a temporary ID, even
                // across selections, since cover and waveform caches use it.
                self.files.last_id -= 1;
                track.id = self.files.last_id;
                queue.push(track.id);
                self.files.temporary.insert(track.id, track);
            }
        }
        self.playback_context_label = crate::i18n::tr("Fichiers ouverts", "Opened files").into();
        self.play_track(queue[0], Some(queue));
    }
}

impl SonydyApp {
    pub(super) fn poll_open_files(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(rx) = &self.files.pending else {
            return false;
        };
        let tracks = match rx.try_recv() {
            Ok(tracks) => tracks,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => Vec::new(),
        };
        self.files.pending = None;
        if tracks.is_empty() {
            self.show_toast(crate::i18n::tr(
                "Aucun fichier audio accessible",
                "No accessible audio files",
            ));
        } else {
            self.play_files(tracks);
            self.queue_search_query.clear();
            self.library_queue_open = false;
            self.open_now_playing(window, cx);
        }
        true
    }

    pub fn toggle_favorite(&mut self, id: i64) {
        if self.require_library_track(id) {
            self.session.as_mut().unwrap().toggle_favorite(id);
        }
    }

    pub(super) fn require_library_track(&mut self, id: i64) -> bool {
        if id < 0 {
            self.show_toast(crate::i18n::tr(
                "Ajoutez d’abord ce fichier à la bibliothèque",
                "Add this file to the library first",
            ));
            return false;
        }
        true
    }
}
