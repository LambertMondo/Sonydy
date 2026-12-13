use crate::audio::is_supported_audio_file;
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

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
                && event.paths.iter().any(|p| is_supported_audio_file(p))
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
