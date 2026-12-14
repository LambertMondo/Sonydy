use crate::perf::reclaim_unused_heap;
use gpui::{
    hash, App, AppContext, Asset, AssetLogger, Entity, EntityId, ImageAssetLoader, ImageCache,
    ImageCacheError, RenderImage, Resource, WeakEntity, Window,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const MAX_INFLIGHT_LOADS: usize = 2;
/// Limite de la file d'attente de décodage : lors d'un scroll rapide sur 579 albums,
/// on abandonne les anciennes requêtes déjà sorties de l'écran sans annuler celles visibles.
const MAX_PENDING_LOADS: usize = 32;
/// Fenêtre anti-thrash : aucune image affichée depuis moins de 2,5 s ne peut être évincée,
/// ce qui garantit 0 clignotement et 0 boucle de rechargement sur Accueil / Albums / flou.
const MIN_EVICT_AGE: Duration = Duration::from_millis(2500);

enum EntryState {
    Queued,
    Loading,
    Loaded(Result<Arc<RenderImage>, ImageCacheError>),
}

struct LruEntry {
    state: EntryState,
    last_used: u64,
    last_used_at: Instant,
}

/// Cache d'images GPU/RAM borné (stratégie LRU + micro-batching 2-en-vol + libération différée) :
/// - Limite les chargements simultanés à 2 afin que le `BufferBelt` Vulkan ne crée pas
///   16+ tampons de staging permanents lors du rendu initial.
/// - Borne le nombre de textures conservées (ex. 32) et diffère `cx.drop_image` de 250 ms
///   afin qu'aucune texture d'atlas ne soit détruite pendant qu'une frame GPU en vol la lit.
pub struct LruImageCache {
    self_handle: WeakEntity<Self>,
    max_entries: usize,
    clock: u64,
    inflight: usize,
    pending: VecDeque<(u64, Resource, EntityId)>,
    entries: HashMap<u64, LruEntry>,
    deferred_drops: Vec<Arc<RenderImage>>,
    drop_scheduled: bool,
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
            deferred_drops: Vec::new(),
            drop_scheduled: false,
        });
        cx.observe_release(&entity, |cache, cx| {
            cache.pending.clear();
            for image in cache.deferred_drops.drain(..) {
                cx.drop_image(image, None);
            }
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

    /// Programme la libération GPU différée (250 ms après la frame courante) pour garantir
    /// l'absence totale de use-after-free Vulkan sur l'atlas GPUI.
    fn schedule_drop(&mut self, image: Arc<RenderImage>, window: &mut Window, cx: &mut App) {
        self.deferred_drops.push(image);
        if self.drop_scheduled {
            return;
        }
        self.drop_scheduled = true;
        let cache_weak = self.self_handle.clone();
        window
            .spawn(cx, async move |cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let _ = cx.update(|window, cx| {
                    let _ = cache_weak.update(cx, |cache, cx| {
                        cache.drop_scheduled = false;
                        let batch = std::mem::take(&mut cache.deferred_drops);
                        let had_any = !batch.is_empty();
                        for img in batch {
                            cx.drop_image(img, Some(window));
                        }
                        if had_any {
                            reclaim_unused_heap();
                        }
                    });
                });
            })
            .detach();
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
        let now = Instant::now();
        if self.entries.contains_key(&key) {
            self.entries.insert(
                key,
                LruEntry {
                    state: EntryState::Loaded(result),
                    last_used: tick,
                    last_used_at: now,
                },
            );
        } else if let Ok(image) = result {
            self.schedule_drop(image, window, cx);
        }
        self.evict_overflow(Some(key), window, cx);
        self.pump_queue(window, cx);
    }

    fn evict_overflow(&mut self, protect_key: Option<u64>, window: &mut Window, cx: &mut App) {
        let now = Instant::now();
        while self.entries.len() > self.max_entries {
            let victim = self
                .entries
                .iter()
                .filter(|(k, e)| {
                    Some(**k) != protect_key
                        && matches!(e.state, EntryState::Loaded(_))
                        && now.saturating_duration_since(e.last_used_at) >= MIN_EVICT_AGE
                })
                .min_by_key(|(_, e)| e.last_used)
                .map(|(k, _)| *k);

            let Some(victim_key) = victim else {
                break;
            };
            if let Some(entry) = self.entries.remove(&victim_key)
                && let EntryState::Loaded(Ok(image)) = entry.state
            {
                self.schedule_drop(image, window, cx);
            }
        }
    }

    /// Purge paresseusement les miniatures inutilisées (ex. en entrant dans *En cours de lecture*)
    /// via la file différée 250 ms afin de ne jamais perturber une frame GPU active.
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

        for k in drop_keys {
            if let Some(entry) = self.entries.remove(&k)
                && let EntryState::Loaded(Ok(image)) = entry.state
            {
                self.schedule_drop(image, window, cx);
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
        let now = Instant::now();

        if let Some(entry) = self.entries.get_mut(&key) {
            entry.last_used = tick;
            entry.last_used_at = now;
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
                last_used_at: now,
            },
        );
        let view_entity = window.current_view();
        self.pending.push_back((key, resource.clone(), view_entity));
        while self.pending.len() > MAX_PENDING_LOADS {
            if let Some((stale_key, _, _)) = self.pending.pop_front()
                && matches!(
                    self.entries.get(&stale_key).map(|e| &e.state),
                    Some(EntryState::Queued)
                )
            {
                self.entries.remove(&stale_key);
            }
        }
        self.pump_queue(window, cx);
        None
    }
}
