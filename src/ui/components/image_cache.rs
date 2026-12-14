use gpui::{
    hash, App, AppContext, Asset, AssetLogger, Entity, ImageAssetLoader, ImageCache,
    ImageCacheError, RenderImage, Resource, WeakEntity, Window,
};
use std::collections::HashMap;
use std::sync::Arc;

enum EntryState {
    Loading,
    Loaded(Result<Arc<RenderImage>, ImageCacheError>),
}

struct LruEntry {
    state: EntryState,
    last_used: u64,
}

/// Cache d'images GPU/RAM borné (stratégie LRU) :
/// garantit que la mémoire RAM et les textures atlas Vulkan restent faibles même
/// avec des milliers d'albums, en appelant `cx.drop_image` dès qu'une entrée est évincée.
pub struct LruImageCache {
    self_handle: WeakEntity<Self>,
    max_entries: usize,
    clock: u64,
    entries: HashMap<u64, LruEntry>,
}

impl LruImageCache {
    pub fn new(max_entries: usize, cx: &mut App) -> Entity<Self> {
        let entity = cx.new(|cx| Self {
            self_handle: cx.weak_entity(),
            max_entries: max_entries.max(12),
            clock: 0,
            entries: HashMap::new(),
        });
        cx.observe_release(&entity, |cache, cx| {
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

    fn finish_load(
        &mut self,
        key: u64,
        result: Result<Arc<RenderImage>, ImageCacheError>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let tick = self.next_tick();
        self.entries.insert(
            key,
            LruEntry {
                state: EntryState::Loaded(result),
                last_used: tick,
            },
        );
        self.evict_overflow(Some(key), window, cx);
    }

    fn evict_overflow(&mut self, protect_key: Option<u64>, window: &mut Window, cx: &mut App) {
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
            }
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
                EntryState::Loading => None,
                EntryState::Loaded(res) => Some(res.clone()),
            };
        }

        self.entries.insert(
            key,
            LruEntry {
                state: EntryState::Loading,
                last_used: tick,
            },
        );

        let fut = AssetLogger::<ImageAssetLoader>::load(resource.clone(), cx);
        let cache_weak = self.self_handle.clone();
        let view_entity = window.current_view();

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

        None
    }
}
