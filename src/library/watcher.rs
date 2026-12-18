use crate::audio::is_supported_audio_file;
use notify::event::{AccessKind, AccessMode};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

// Lire un titre (décodage, analyse de forme d’onde) ne modifie pas la bibliothèque.
fn affects_library(event: &Event) -> bool {
    let changed = match event.kind {
        EventKind::Access(access) => access == AccessKind::Close(AccessMode::Write),
        _ => true,
    };
    changed && event.paths.iter().any(|p| is_supported_audio_file(p))
}

pub struct LibraryWatcher {
    watcher: Option<RecommendedWatcher>,
    dirty: Arc<AtomicBool>,
}

impl LibraryWatcher {
    pub fn new() -> Self {
        let dirty = Arc::new(AtomicBool::new(false));
        let dirty_cb = Arc::clone(&dirty);

        let watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
            if let Ok(event) = res
                && affects_library(&event)
            {
                dirty_cb.store(true, Ordering::Release);
            }
        })
        .ok();

        Self { watcher, dirty }
    }

    pub fn update_folders(&mut self, folders: &[PathBuf], enabled: bool) {
        // Recrée proprement le watcher pour repartir des dossiers exacts
        *self = Self::new();
        if !enabled {
            return;
        }
        if let Some(watcher) = &mut self.watcher {
            for folder in folders {
                if folder.exists()
                    && let Err(err) = watcher.watch(folder, RecursiveMode::Recursive)
                {
                    log::warn!(
                        "Impossible de surveiller le dossier {} : {err}",
                        folder.display()
                    );
                }
            }
        }
    }

    pub fn take_dirty(&self) -> bool {
        self.dirty.swap(false, Ordering::AcqRel)
    }
}

#[test]
fn playback_does_not_trigger_rescan_but_edits_do() {
    let audio = |kind| Event::new(kind).add_path(PathBuf::from("piste.flac"));
    for access in [
        AccessKind::Open(AccessMode::Any),
        AccessKind::Read,
        AccessKind::Close(AccessMode::Read),
    ] {
        assert!(!affects_library(&audio(EventKind::Access(access))));
    }
    for change in [
        EventKind::Access(AccessKind::Close(AccessMode::Write)),
        EventKind::Modify(notify::event::ModifyKind::Any),
        EventKind::Create(notify::event::CreateKind::File),
        EventKind::Remove(notify::event::RemoveKind::File),
    ] {
        assert!(affects_library(&audio(change)));
        assert!(!affects_library(&Event::new(change).add_path(PathBuf::from("notes.txt"))));
    }
}
