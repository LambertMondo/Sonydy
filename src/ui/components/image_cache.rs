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
const MAX_PENDING_LOADS: usize = 28;
/// Fenêtre anti-thrash pour les miniatures de liste (`_th.jpg` ~82 Ko) : aucune miniature
/// affichée depuis moins de 2,5 s n'est évincée → 0 clignotement au repos.
const MIN_EVICT_AGE: Duration = Duration::from_millis(2500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ImageTier {
    /// Grande pochette active (`_sq.jpg`, ~640 Ko RGBA) : 1 seul slot actif, remplacé en place !
    HeroSquare,
    /// Fond flouté actif (`_blur3.jpg`, ~83 Ko RGBA) : 1 seul slot actif, remplacé en place !
    BackdropBlur,
    /// Miniature légère de liste (`_th.jpg`, ~82 Ko RGBA) : budget LRU borné (~2,6 Mo max).
    Thumbnail,
}

fn classify_resource(resource: &Resource) -> ImageTier {
    if let Resource::Path(path) = resource
        && let Some(name) = path.file_name().and_then(|n| n.to_str())
    {
        if name.contains("_sq.") {
            return ImageTier::HeroSquare;
        }
        if name.contains("_blur3.") || name.contains("_blur2.") || name.contains("_blur.") {
            return ImageTier::BackdropBlur;
        }
    }
    ImageTier::Thumbnail
}

enum EntryState {
    Queued,
    Loading,
    Loaded(Result<Arc<RenderImage>, ImageCacheError>),
}

struct LruEntry {
    tier: ImageTier,
    state: EntryState,
    last_used: u64,
    last_used_at: Instant,
}

/// Cache d'images GPU/RAM à remplacement en place :
/// - Les grandes pochettes (`_sq.jpg`, 640 Ko) et fonds floutés (`_blur3.jpg`) sont gérés
///   en **remplacement strict 1-pour-1** : dès que la nouvelle piste est décodée, l'ancienne
///   texture est libérée immédiatement (zéro accumulation ~1 Mo/piste lors des sauts de morceaux).
/// - Les miniatures de liste (`_th.jpg`, 82 Ko) restent dans un cache LRU serré (`max_thumbs`),
///   protégé 2,5 s contre le clignotement.
pub struct LruImageCache {
    self_handle: WeakEntity<Self>,
    max_thumbs: usize,
    clock: u64,
    inflight: usize,
    active_hero_key: Option<u64>,
    active_blur_key: Option<u64>,
    pending: VecDeque<(u64, Resource, EntityId)>,
    entries: HashMap<u64, LruEntry>,
    deferred_drops: Vec<Arc<RenderImage>>,
    drop_scheduled: bool,
}

impl LruImageCache {
    pub fn new(max_thumbs: usize, cx: &mut App) -> Entity<Self> {
        let entity = cx.new(|cx| Self {
            self_handle: cx.weak_entity(),
            max_thumbs: max_thumbs.max(16),
            clock: 0,
            inflight: 0,
            active_hero_key: None,
            active_blur_key: None,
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

    /// Programme la libération GPU différée (220 ms après la frame courante) pour garantir
    /// l'absence totale de use-after-free Vulkan sur l'atlas GPUI, puis rend la RAM à l'OS.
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
                    .timer(Duration::from_millis(220))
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

    fn remove_and_drop(&mut self, key: u64, window: &mut Window, cx: &mut App) {
        if let Some(entry) = self.entries.remove(&key)
            && let EntryState::Loaded(Ok(image)) = entry.state
        {
            self.schedule_drop(image, window, cx);
        }
        if self.active_hero_key == Some(key) {
            self.active_hero_key = None;
        }
        if self.active_blur_key == Some(key) {
            self.active_blur_key = None;
        }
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
        if let Some(tier) = self.entries.get(&key).map(|e| e.tier) {
            self.entries.insert(
                key,
                LruEntry {
                    tier,
                    state: EntryState::Loaded(result),
                    last_used: tick,
                    last_used_at: now,
                },
            );

            // Remplacement strict 1-pour-1 : dès que la nouvelle grande pochette ou le nouveau
            // fond flouté est prêt, on libère immédiatement le précédent (0 clignotement, 0 hausse RAM).
            match tier {
                ImageTier::HeroSquare => {
                    if let Some(prev) = self.active_hero_key.replace(key)
                        && prev != key
                    {
                        self.remove_and_drop(prev, window, cx);
                    }
                    // Nettoie également tout ancien `_sq.` qui aurait pu rester en attente
                    let stale_heroes: Vec<u64> = self
                        .entries
                        .iter()
                        .filter(|(k, e)| **k != key && e.tier == ImageTier::HeroSquare)
                        .map(|(k, _)| *k)
                        .collect();
                    for stale in stale_heroes {
                        self.remove_and_drop(stale, window, cx);
                    }
                }
                ImageTier::BackdropBlur => {
                    if let Some(prev) = self.active_blur_key.replace(key)
                        && prev != key
                    {
                        self.remove_and_drop(prev, window, cx);
                    }
                    let stale_blurs: Vec<u64> = self
                        .entries
                        .iter()
                        .filter(|(k, e)| **k != key && e.tier == ImageTier::BackdropBlur)
                        .map(|(k, _)| *k)
                        .collect();
                    for stale in stale_blurs {
                        self.remove_and_drop(stale, window, cx);
                    }
                }
                ImageTier::Thumbnail => {
                    self.evict_thumb_overflow(Some(key), window, cx);
                }
            }
        } else if let Ok(image) = result {
            self.schedule_drop(image, window, cx);
        }
        self.pump_queue(window, cx);
    }

    fn evict_thumb_overflow(
        &mut self,
        protect_key: Option<u64>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let now = Instant::now();
        loop {
            let thumb_count = self
                .entries
                .values()
                .filter(|e| e.tier == ImageTier::Thumbnail)
                .count();
            if thumb_count <= self.max_thumbs {
                break;
            }
            let victim = self
                .entries
                .iter()
                .filter(|(k, e)| {
                    e.tier == ImageTier::Thumbnail
                        && Some(**k) != protect_key
                        && matches!(e.state, EntryState::Loaded(_))
                        && now.saturating_duration_since(e.last_used_at) >= MIN_EVICT_AGE
                })
                .min_by_key(|(_, e)| e.last_used)
                .map(|(k, _)| *k);

            let Some(victim_key) = victim else {
                break;
            };
            self.remove_and_drop(victim_key, window, cx);
        }
    }

    /// Libère explicitement les images devenues obsolètes (ex. changement de morceau actif).
    pub fn evict_paths(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut App) {
        for p in paths {
            let key = hash(&Resource::Path(Arc::from(p.as_path())));
            self.pending.retain(|(k, _, _)| *k != key);
            self.remove_and_drop(key, window, cx);
        }
    }

    /// Purge les miniatures inutilisées (ex. en entrant dans *En cours de lecture*)
    /// via la file différée 220 ms afin de ne jamais perturber une frame GPU active.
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
            self.remove_and_drop(k, window, cx);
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

        let tier = classify_resource(resource);
        self.entries.insert(
            key,
            LruEntry {
                tier,
                state: EntryState::Queued,
                last_used: tick,
                last_used_at: now,
            },
        );
        let view_entity = window.current_view();

        // Priorité absolue à la pochette active et au fond flouté (en tête de file)
        if tier != ImageTier::Thumbnail {
            self.pending
                .push_front((key, resource.clone(), view_entity));
        } else {
            self.pending.push_back((key, resource.clone(), view_entity));
        }

        while self.pending.len() > MAX_PENDING_LOADS {
            if let Some((stale_key, _, _)) = self.pending.pop_back()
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
