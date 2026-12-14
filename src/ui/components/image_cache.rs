use crate::perf::reclaim_unused_heap;
use gpui::{
    hash, App, AppContext, Asset, AssetLogger, Entity, EntityId, ImageAssetLoader, ImageCache,
    ImageCacheError, RenderImage, Resource, WeakEntity, Window,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;

const MAX_INFLIGHT_LOADS: usize = 2;

enum EntryState {
    Queued,
    Loading,
    Loaded(Result<Arc<RenderImage>, ImageCacheError>),
}

struct LruEntry {
    state: EntryState,
    last_used: u64,
}

/// Cache d'images GPU/RAM borné (stratégie LRU + micro-batching 2-en-vol) :
/// - Limite les chargements simultanés à 2 afin que le `BufferBelt` Vulkan ne crée pas
///   16+ tampons de staging permanents lors du rendu initial.
/// - Borne le nombre de textures conservées (ex. 32) et appelle `cx.drop_image` dès
///   l'éviction ou le changement de vue (ex. ouverture de *En cours de lecture*).
pub struct LruImageCache {
    self_handle: WeakEntity<Self>,
    max_entries: usize,
    clock: u64,
    inflight: usize,
    pending: VecDeque<(u64, Resource, EntityId)>,
    entries: HashMap<u64, LruEntry>,
}

impl LruImageCache {
    pub fn new(max_entries: usize, cx: &mut App) -> Entity<Self> {
        let entity = cx.new(|cx| Self {
            self_handle: cx.weak_entity(),
            max_entries: max_entries.max(8),
            clock: 0,
            inflight: 0,
            pending: VecDeque::new(),
            entries: HashMap::new(),
        });
        cx.observe_release(&entity, |cache, cx| {
            cache.pending.clear();
            for (_, entry) in cache.entries.drain() {
                if let EntryState::Loaded(Ok(image)) = entry.state {
                    cx.drop_image(image, None);
                }
            }
        })
        .detach();
        entity
    }

    fn next_tick(&mut self) -> u64 {
        self.clock = self.clock.wrapping_add(1);
        self.clock
    }

    fn start_load(
        &mut self,
        key: u64,
        resource: Resource,
        view_entity: EntityId,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inflight += 1;
        if let Some(entry) = self.entries.get_mut(&key) {
            entry.state = EntryState::Loading;
        }

        let fut = AssetLogger::<ImageAssetLoader>::load(resource, cx);
        let cache_weak = self.self_handle.clone();

        window
            .spawn(cx, async move |cx| {
                let res = cx.background_executor().spawn(fut).await;
                let _ = cx.update(|window, cx| {
                    let _ = cache_weak.update(cx, |cache, cx| {
                        cache.finish_load(key, res, window, cx);
                    });
                    window.on_next_frame(move |_, cx| {
                        cx.notify(view_entity);
                    });
                });
            })
            .detach();
    }

    fn pump_queue(&mut self, window: &mut Window, cx: &mut App) {
        while self.inflight < MAX_INFLIGHT_LOADS {
            let Some((key, resource, view_entity)) = self.pending.pop_front() else {
                break;
            };
            if matches!(
                self.entries.get(&key).map(|e| &e.state),
                Some(EntryState::Queued)
            ) {
                self.start_load(key, resource, view_entity, window, cx);
            }
        }
    }

    fn finish_load(
        &mut self,
        key: u64,
        result: Result<Arc<RenderImage>, ImageCacheError>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inflight = self.inflight.saturating_sub(1);
        let tick = self.next_tick();
        if self.entries.contains_key(&key) {
            self.entries.insert(
                key,
                LruEntry {
                    state: EntryState::Loaded(result),
                    last_used: tick,
                },
            );
        } else if let Ok(image) = result {
            // Entrée purgée pendant le décodage → libérer immédiatement
            cx.drop_image(image, Some(window));
        }
        self.evict_overflow(Some(key), window, cx);
        self.pump_queue(window, cx);
    }

    fn evict_overflow(&mut self, protect_key: Option<u64>, window: &mut Window, cx: &mut App) {
        let mut evicted_any = false;
        while self.entries.len() > self.max_entries {
            let victim = self
                .entries
                .iter()
                .filter(|(k, e)| {
                    Some(**k) != protect_key && matches!(e.state, EntryState::Loaded(_))
                })
                .min_by_key(|(_, e)| e.last_used)
                .map(|(k, _)| *k);

            let Some(victim_key) = victim else {
                break;
            };
            if let Some(entry) = self.entries.remove(&victim_key)
                && let EntryState::Loaded(Ok(image)) = entry.state
            {
                cx.drop_image(image, Some(window));
                evicted_any = true;
            }
        }
        if evicted_any {
            reclaim_unused_heap();
        }
    }

    /// Purge toutes les miniatures inutilisées (ex. en entrant dans *En cours de lecture*)
    /// pour ne conserver en RAM/VRAM que la pochette active et son fond flouté.
    pub fn retain_only(&mut self, keep_paths: &[PathBuf], window: &mut Window, cx: &mut App) {
        let keep_keys: HashSet<u64> = keep_paths
            .iter()
            .map(|p| hash(&Resource::Path(Arc::from(p.as_path()))))
            .collect();

        self.pending.retain(|(k, _, _)| keep_keys.contains(k));

        let drop_keys: Vec<u64> = self
            .entries
            .keys()
            .copied()
            .filter(|k| !keep_keys.contains(k))
            .collect();

        let mut dropped = false;
        for k in drop_keys {
            if let Some(entry) = self.entries.remove(&k)
                && let EntryState::Loaded(Ok(image)) = entry.state
            {
                cx.drop_image(image, Some(window));
                dropped = true;
            }
        }
        if dropped {
            reclaim_unused_heap();
        }
    }
}

impl ImageCache for LruImageCache {
    fn load(
        &mut self,
        resource: &Resource,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        let key = hash(resource);
        let tick = self.next_tick();

        if let Some(entry) = self.entries.get_mut(&key) {
            entry.last_used = tick;
            return match &entry.state {
                EntryState::Queued | EntryState::Loading => None,
                EntryState::Loaded(res) => Some(res.clone()),
            };
        }

        self.entries.insert(
            key,
            LruEntry {
                state: EntryState::Queued,
                last_used: tick,
            },
        );
        let view_entity = window.current_view();
        self.pending.push_back((key, resource.clone(), view_entity));
        self.pump_queue(window, cx);
        None
    }
}
