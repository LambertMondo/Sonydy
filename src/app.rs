use crate::audio::{list_output_devices, AudioCommand, AudioEngine, PlaybackSnapshot};
use crate::integrations::{MprisBridge, MprisCommand, MprisStateUpdate};
use crate::library::artwork::{ensure_blurred_artwork, resolve_display_artwork};
use crate::library::{scan_folders, scan_single_files, LibraryWatcher, ScanReport};
use crate::models::{
    AccentPreset, Album, AllTracksSort, AppSettings, FontScale, ListDensity, Playlist, RepeatMode,
    ThemeId, Track,
};
use crate::perf::reclaim_unused_heap;
use crate::storage::{db_path, load_settings, save_settings, Database};
use crate::theme::ThemePalette;
use crate::ui::components::image_cache::LruImageCache;
use crate::ui::layout::render_shell;
use gpui::{
    prelude::*, px, size, Context, Entity, FocusHandle, Focusable, KeyDownEvent, ListAlignment,
    ListState, Render, ScrollStrategy, UniformListScrollHandle, Window,
};
use rand::Rng;
use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeTab {
    AllTracks,
    MostPlayed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveView {
    Home,
    Albums,
    AlbumDetail(String),
    Favorites,
    Playlists,
    PlaylistDetail(i64),
    Settings,
}

impl ActiveView {
    pub fn title(&self) -> &'static str {
        match self {
            ActiveView::Home => "Accueil",
            ActiveView::Albums | ActiveView::AlbumDetail(_) => "Albums",
            ActiveView::Favorites => "Favoris",
            ActiveView::Playlists | ActiveView::PlaylistDetail(_) => "Playlists",
            ActiveView::Settings => "Paramètres",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveInput {
    None,
    Search,
    QueueSearch,
    NewPlaylistName,
    NewPlaylistDesc,
}

/// Construit une liste aléatoire (Fisher-Yates) en plaçant `current_first` en tête (index 0)
/// afin que Précédent et Suivant parcourent de façon déterministe et réversible l'ordre mélangé.
pub fn build_shuffled_queue(base: &[i64], current_first: Option<i64>) -> Vec<i64> {
    let mut out = base.to_vec();
    if out.len() <= 1 {
        return out;
    }

    let start = if let Some(cur) = current_first
        && let Some(pos) = out.iter().position(|&id| id == cur)
    {
        out.swap(0, pos);
        1
    } else {
        0
    };

    let mut rng = rand::rng();
    for i in ((start + 1)..out.len()).rev() {
        let j = rng.random_range(start..=i);
        out.swap(i, j);
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModalState {
    None,
    CreatePlaylist { name: String, description: String },
    AddToPlaylist { track_id: i64 },
}

pub struct SonydyApp {
    pub db: Database,
    pub audio: AudioEngine,
    pub mpris: MprisBridge,
    pub watcher: LibraryWatcher,

    pub settings: AppSettings,
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub playlists: Vec<Playlist>,
    pub output_devices: Vec<String>,
    pub track_index: HashMap<i64, usize>,
    pub all_track_ids: Vec<i64>,
    pub most_played_ids: Vec<i64>,
    pub image_cache: Entity<LruImageCache>,

    // Playback & Queue
    pub playback: PlaybackSnapshot,
    /// File ordonnée d'origine (contexte album / playlist / bibliothèque)
    pub base_queue: Vec<i64>,
    /// File active réellement jouée (identique à `base_queue` ou mélangée Fisher-Yates)
    pub queue: Vec<i64>,
    pub current_track_id: Option<i64>,
    pub blurred_backdrop: Option<PathBuf>,

    // UI Navigation & Interactive state
    pub active_view: ActiveView,
    pub home_tab: HomeTab,
    pub search_query: String,
    pub queue_search_query: String,
    pub active_input: ActiveInput,
    pub now_playing_open: bool,
    pub now_playing_mobile_queue: bool,
    pub modal: ModalState,
    pub is_scanning: bool,
    pub toast: Option<(String, Instant)>,

    // Window UX state (double-clic barre titre, bascule mode compact, repli rail, recherche mobile)
    pub last_titlebar_click: Option<Instant>,
    pub is_compact_window: bool,
    pub sidebar_collapsed: bool,
    pub mobile_search_open: bool,
    pub queue_scroll_handle: UniformListScrollHandle,
    /// Tranche réellement visible `(start, end)` dans la file virtualisée (mise à jour au rendu)
    pub queue_visible_range: Rc<Cell<(usize, usize)>>,
    /// Liste virtualisée à hauteur variable de l'Accueil (en-tête scrollable + pistes)
    pub home_list_state: ListState,
    /// Signature `(nb_items, onglet, tri, layout)` pour ne réinitialiser `home_list_state` qu'au besoin
    pub home_list_sig: Cell<(usize, u8, u8, u8)>,

    // Animation epochs (pilotent `gpui::AnimationExt` à 60 FPS uniquement pendant les transitions)
    pub page_anim_epoch: usize,
    pub sidebar_anim_epoch: usize,
    pub search_anim_epoch: usize,
    pub np_anim_epoch: usize,
    pub sheet_anim_epoch: usize,
    pub modal_anim_epoch: usize,
    pub toast_anim_epoch: usize,

    // Collecteur mémoire périodique (glibc `malloc_trim(0)` + SQLite `shrink_memory`)
    last_gc_at: Instant,
    gc_pending: bool,

    // Background scan completion channel
    scan_tx: Sender<ScanReport>,
    scan_rx: Receiver<ScanReport>,

    // Last pushed MPRIS summary to avoid spamming D-Bus
    last_mpris_key: (Option<i64>, bool, u64),
    pub focus_handle: FocusHandle,
}

impl Focusable for SonydyApp {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl SonydyApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = load_settings();
        let db = Database::open(&db_path()).expect("Impossible d'ouvrir la base SQLite Sonydy");
        let tracks = db.list_all_tracks().unwrap_or_default();
        let albums = Album::build_from_tracks(&tracks);
        let playlists = db.list_playlists().unwrap_or_default();
        let output_devices = list_output_devices();

        let audio = AudioEngine::spawn(
            settings.volume,
            settings.output_device.clone(),
            settings.high_precision_resampling,
        );
        let mpris = MprisBridge::spawn();
        let mut watcher = LibraryWatcher::new();
        watcher.update_folders(&settings.library_folders, settings.watch_folders);

        let (scan_tx, scan_rx) = mpsc::channel();
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window);

        let image_cache = LruImageCache::new(56, cx);
        db.shrink_memory();

        let mut app = Self {
            db,
            audio,
            mpris,
            watcher,
            settings,
            tracks,
            albums,
            playlists,
            output_devices,
            track_index: HashMap::new(),
            all_track_ids: Vec::new(),
            most_played_ids: Vec::new(),
            image_cache,
            playback: PlaybackSnapshot::default(),
            base_queue: Vec::new(),
            queue: Vec::new(),
            current_track_id: None,
            blurred_backdrop: None,
            active_view: ActiveView::Home,
            home_tab: HomeTab::AllTracks,
            search_query: String::new(),
            queue_search_query: String::new(),
            active_input: ActiveInput::None,
            now_playing_open: false,
            now_playing_mobile_queue: false,
            modal: ModalState::None,
            is_scanning: false,
            toast: None,
            last_titlebar_click: None,
            is_compact_window: false,
            sidebar_collapsed: false,
            mobile_search_open: false,
            queue_scroll_handle: UniformListScrollHandle::new(),
            queue_visible_range: Rc::new(Cell::new((0, 0))),
            home_list_state: ListState::new(0, ListAlignment::Top, px(220.0)),
            home_list_sig: Cell::new((0, 255, 255, 255)),
            page_anim_epoch: 0,
            sidebar_anim_epoch: 0,
            search_anim_epoch: 0,
            np_anim_epoch: 0,
            sheet_anim_epoch: 0,
            modal_anim_epoch: 0,
            toast_anim_epoch: 0,
            last_gc_at: Instant::now(),
            gc_pending: false,
            scan_tx,
            scan_rx,
            last_mpris_key: (None, false, 0),
            focus_handle,
        };

        app.rebuild_indexes();
        app.base_queue = app.all_track_ids.clone();
        app.current_track_id = app.all_track_ids.first().copied();
        app.queue = if app.settings.shuffle {
            build_shuffled_queue(&app.base_queue, app.current_track_id)
        } else {
            app.base_queue.clone()
        };
        app.refresh_blurred_backdrop();

        // Observe les changements de taille / maximisation de fenêtre
        cx.observe_window_appearance(window, |_, window, _| {
            window.refresh();
        })
        .detach();

        // Purge différée du tas post-compilation Naga (1.2 s) puis rescan différé (1.8 s)
        // afin d'éviter tout chevauchement de pic RAM au démarrage.
        let has_folders = !app.settings.library_folders.is_empty();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1200))
                .await;
            reclaim_unused_heap();
            if has_folders {
                cx.background_executor()
                    .timer(Duration::from_millis(600))
                    .await;
                let _ = this.update(cx, |app, cx| {
                    app.trigger_rescan(false);
                    cx.notify();
                });
            }
        })
        .detach();

        // Boucle périodique économique (5 Hz — aucun redessin à l'arrêt)
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                let keep_going = this.update(cx, |app, cx| {
                    app.tick(cx);
                });
                if keep_going.is_err() {
                    break;
                }
            }
        })
        .detach();

        app
    }

    pub fn open_now_playing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.now_playing_open {
            self.np_anim_epoch = self.np_anim_epoch.wrapping_add(1);
        }
        self.now_playing_open = true;
        self.gc_pending = true;
        self.scroll_queue_to_current();
        let mut keep = Vec::with_capacity(3);
        if let Some(blur) = &self.blurred_backdrop {
            keep.push(blur.clone());
        }
        if let Some(art) = self.current_track().and_then(|t| t.artwork_path.as_deref()) {
            if let Some(sq) = resolve_display_artwork(art, true) {
                keep.push(sq);
            }
            if let Some(th) = resolve_display_artwork(art, false) {
                keep.push(th);
            }
        }
        self.image_cache.update(cx, |cache, cx| {
            cache.retain_only(&keep, window, cx);
        });
    }

    /// Positionne la file d'attente exactement sur le morceau actuellement joué (en haut de liste).
    pub fn scroll_queue_to_current(&self) {
        let active_queue = if self.queue.is_empty() {
            &self.all_track_ids
        } else {
            &self.queue
        };
        if let Some(cur_id) = self.current_track_id
            && let Some(pos) = active_queue.iter().position(|&id| id == cur_id)
        {
            self.queue_scroll_handle
                .scroll_to_item_strict(pos, ScrollStrategy::Top);
        }
    }

    pub fn open_search(&mut self, window: &mut Window) {
        self.modal = ModalState::None;
        self.now_playing_open = false;
        self.mobile_search_open = true;
        self.focus_handle.focus(window);
        self.active_input = ActiveInput::Search;
        self.search_anim_epoch = self.search_anim_epoch.wrapping_add(1);
    }

    pub fn close_now_playing(&mut self) {
        if self.now_playing_open {
            self.now_playing_open = false;
            self.now_playing_mobile_queue = false;
            self.queue_search_query.clear();
            if self.active_input == ActiveInput::QueueSearch {
                self.active_input = ActiveInput::None;
            }
            self.page_anim_epoch = self.page_anim_epoch.wrapping_add(1);
            self.gc_pending = true;
        }
    }

    pub fn toggle_sidebar_collapsed(&mut self) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        self.sidebar_anim_epoch = self.sidebar_anim_epoch.wrapping_add(1);
    }

    pub fn open_mobile_queue_sheet(&mut self) {
        if !self.now_playing_mobile_queue {
            self.now_playing_mobile_queue = true;
            self.sheet_anim_epoch = self.sheet_anim_epoch.wrapping_add(1);
        }
        self.scroll_queue_to_current();
    }

    pub fn set_home_tab(&mut self, tab: HomeTab) {
        if self.home_tab != tab {
            self.home_tab = tab;
            self.page_anim_epoch = self.page_anim_epoch.wrapping_add(1);
            self.gc_pending = true;
        }
    }

    pub fn refresh_blurred_backdrop(&mut self) {
        self.blurred_backdrop = self
            .current_track()
            .and_then(|t| t.artwork_path.as_deref())
            .and_then(ensure_blurred_artwork);
    }

    pub fn toggle_compact_window(&mut self, window: &mut Window) {
        let current_w = f32::from(window.viewport_size().width);
        if current_w < 580.0 {
            self.is_compact_window = false;
            window.resize(size(px(1240.0), px(800.0)));
        } else {
            self.is_compact_window = true;
            window.resize(size(px(430.0), px(740.0)));
        }
    }

    pub fn handle_titlebar_mouse_down(&mut self, window: &mut Window) {
        let now = Instant::now();
        if let Some(prev) = self.last_titlebar_click
            && now.duration_since(prev) <= Duration::from_millis(380)
        {
            self.last_titlebar_click = None;
            window.zoom_window();
            return;
        }
        self.last_titlebar_click = Some(now);
        window.start_window_move();
    }

    pub fn palette(&self) -> ThemePalette {
        let ambient = self.current_track().and_then(|t| {
            t.ambient_rgb
                .map(|c1| (c1, t.ambient_secondary_rgb.unwrap_or(c1)))
        });
        ThemePalette::resolve(&self.settings, ambient)
    }

    pub fn font_scale(&self) -> f32 {
        self.settings.font_scale.factor()
    }

    pub fn rebuild_indexes(&mut self) {
        self.track_index.clear();
        self.track_index.reserve(self.tracks.len());
        for (idx, t) in self.tracks.iter().enumerate() {
            self.track_index.insert(t.id, idx);
        }

        // Onglet « Tous les morceaux » : tri alphabétique ou par durée (indépendant des écoutes)
        let mut all_order: Vec<usize> = (0..self.tracks.len()).collect();
        let sort_mode = self.settings.all_tracks_sort;
        all_order.sort_by(|&ia, &ib| {
            let a = &self.tracks[ia];
            let b = &self.tracks[ib];
            match sort_mode {
                AllTracksSort::AlphaAsc => a
                    .title
                    .to_lowercase()
                    .cmp(&b.title.to_lowercase())
                    .then_with(|| a.artist.to_lowercase().cmp(&b.artist.to_lowercase())),
                AllTracksSort::AlphaDesc => b
                    .title
                    .to_lowercase()
                    .cmp(&a.title.to_lowercase())
                    .then_with(|| b.artist.to_lowercase().cmp(&a.artist.to_lowercase())),
                AllTracksSort::DurationDesc => b
                    .duration_secs
                    .total_cmp(&a.duration_secs)
                    .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
                AllTracksSort::DurationAsc => a
                    .duration_secs
                    .total_cmp(&b.duration_secs)
                    .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
            }
        });
        self.all_track_ids = all_order.into_iter().map(|i| self.tracks[i].id).collect();

        // Onglet « Plus écoutés » : uniquement les morceaux déjà écoutés (play_count > 0)
        let mut played_order: Vec<usize> = self
            .tracks
            .iter()
            .enumerate()
            .filter_map(|(i, t)| (t.play_count > 0).then_some(i))
            .collect();
        played_order.sort_by(|&ia, &ib| {
            let a = &self.tracks[ia];
            let b = &self.tracks[ib];
            b.play_count
                .cmp(&a.play_count)
                .then_with(|| b.last_played_at.cmp(&a.last_played_at))
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
        self.most_played_ids = played_order.into_iter().map(|i| self.tracks[i].id).collect();
    }

    pub fn set_all_tracks_sort(&mut self, sort: AllTracksSort) {
        self.settings.all_tracks_sort = sort;
        self.persist_settings();
        self.rebuild_indexes();
    }

    pub fn current_track(&self) -> Option<&Track> {
        let id = self.current_track_id?;
        self.track_by_id(id)
    }

    pub fn track_by_id(&self, id: i64) -> Option<&Track> {
        self.track_index
            .get(&id)
            .and_then(|&idx| self.tracks.get(idx))
    }

    pub fn favorite_track_ids(&self) -> Vec<i64> {
        self.tracks
            .iter()
            .filter(|t| t.is_favorite)
            .map(|t| t.id)
            .collect()
    }

    pub fn show_toast(&mut self, message: impl Into<String>) {
        self.toast = Some((message.into(), Instant::now()));
        self.toast_anim_epoch = self.toast_anim_epoch.wrapping_add(1);
    }

    pub fn persist_settings(&self) {
        if let Err(err) = save_settings(&self.settings) {
            log::warn!("Impossible de sauvegarder settings.json : {err}");
        }
    }

    pub fn reload_library_from_db(&mut self) {
        self.tracks = self.db.list_all_tracks().unwrap_or_default();
        self.albums = Album::build_from_tracks(&self.tracks);
        self.playlists = self.db.list_playlists().unwrap_or_default();
        self.rebuild_indexes();
        if self.queue.is_empty() && !self.all_track_ids.is_empty() {
            self.base_queue = self.all_track_ids.clone();
            self.queue = if self.settings.shuffle {
                build_shuffled_queue(&self.base_queue, self.current_track_id)
            } else {
                self.base_queue.clone()
            };
        }
        if self.current_track_id.is_none() {
            self.current_track_id = self.tracks.first().map(|t| t.id);
        }
        self.refresh_blurred_backdrop();
        self.db.shrink_memory();
        reclaim_unused_heap();
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        let mut needs_redraw = false;

        let snap = self.audio.snapshot();
        let (finished_id, counted_id, err_msg) = self.audio.take_events();

        if snap.is_playing != self.playback.is_playing
            || (snap.position_secs - self.playback.position_secs).abs() >= 0.25
            || (snap.duration_secs - self.playback.duration_secs).abs() >= 0.1
            || snap.track_id != self.playback.track_id
            || snap.muted != self.playback.muted
            || (snap.volume - self.playback.volume).abs() >= 0.005
        {
            self.playback = snap;
            needs_redraw = true;
        }

        if let Some(track_id) = counted_id
            && let Ok(new_count) = self.db.increment_play_count(track_id)
        {
            if let Some(&idx) = self.track_index.get(&track_id)
                && let Some(t) = self.tracks.get_mut(idx)
            {
                t.play_count = new_count;
            }
            self.rebuild_indexes();
            needs_redraw = true;
        }

        if let Some(err) = err_msg {
            self.show_toast(err);
            needs_redraw = true;
        }

        if let Some(done_id) = finished_id {
            self.handle_track_finished(done_id);
            needs_redraw = true;
        }

        for cmd in self.mpris.drain_commands() {
            match cmd {
                MprisCommand::Play => self.play_or_resume(),
                MprisCommand::Pause => self.audio.send(AudioCommand::Pause),
                MprisCommand::PlayPause => self.toggle_play(),
                MprisCommand::Stop => self.audio.send(AudioCommand::Stop),
                MprisCommand::Next => self.next_track(),
                MprisCommand::Previous => self.prev_track(),
                MprisCommand::SeekOffsetSecs(delta) => {
                    self.seek_to(self.playback.position_secs + delta);
                }
                MprisCommand::SetPositionSecs(pos) => self.seek_to(pos),
                MprisCommand::SetVolume(vol) => self.set_volume(vol),
            }
            needs_redraw = true;
        }

        let mpris_key = (
            self.current_track_id,
            self.playback.is_playing,
            self.playback.position_secs.floor() as u64,
        );
        if mpris_key != self.last_mpris_key {
            self.last_mpris_key = mpris_key;
            self.push_mpris_update();
        }

        while let Ok(report) = self.scan_rx.try_recv() {
            self.is_scanning = false;
            self.reload_library_from_db();
            if report.added_or_updated > 0 || report.removed > 0 {
                self.show_toast(format!(
                    "Bibliothèque synchronisée : {} titres ({} nouveaux, {} retirés)",
                    self.tracks.len(),
                    report.added_or_updated,
                    report.removed
                ));
            }
            needs_redraw = true;
        }

        if self.settings.watch_folders && !self.is_scanning && self.watcher.take_dirty() {
            self.trigger_rescan(false);
            needs_redraw = true;
        }

        if let Some((_, created)) = &self.toast
            && created.elapsed() > Duration::from_millis(4000)
        {
            self.toast = None;
            needs_redraw = true;
        }

        // Collecte mémoire automatique (restitution des pages libres au noyau + purge cache SQLite)
        let gc_due = (self.gc_pending && self.last_gc_at.elapsed() >= Duration::from_secs(3))
            || self.last_gc_at.elapsed() >= Duration::from_secs(12);
        if gc_due && !self.is_scanning {
            self.gc_pending = false;
            self.last_gc_at = Instant::now();
            self.db.shrink_memory();
            reclaim_unused_heap();
        }

        if needs_redraw {
            cx.notify();
        }
    }

    fn push_mpris_update(&self) {
        let update = if let Some(track) = self.current_track() {
            MprisStateUpdate {
                title: track.title.clone(),
                artist: track.artist.clone(),
                album: track.album.clone(),
                artwork_path: track.artwork_path.clone(),
                duration_secs: self.playback.duration_secs.max(track.duration_secs),
                position_secs: self.playback.position_secs,
                is_playing: self.playback.is_playing,
                has_track: true,
                volume: self.settings.volume,
            }
        } else {
            MprisStateUpdate {
                has_track: false,
                volume: self.settings.volume,
                ..Default::default()
            }
        };
        self.mpris.push_update(update);
    }

    // =========================================================================
    // ACTIONS LECTURE
    // =========================================================================

    pub fn play_track(&mut self, track_id: i64, context_queue: Option<Vec<i64>>) {
        let Some(track) = self.track_by_id(track_id).cloned() else {
            return;
        };
        if let Some(q) = context_queue
            && !q.is_empty()
        {
            self.base_queue = q;
            self.queue = if self.settings.shuffle {
                build_shuffled_queue(&self.base_queue, Some(track_id))
            } else {
                self.base_queue.clone()
            };
        } else if !self.queue.contains(&track_id) {
            self.base_queue = self.all_track_ids.clone();
            self.queue = if self.settings.shuffle {
                build_shuffled_queue(&self.base_queue, Some(track_id))
            } else {
                self.base_queue.clone()
            };
        }

        self.current_track_id = Some(track.id);
        self.playback.track_id = Some(track.id);
        self.playback.duration_secs = track.duration_secs;
        self.playback.position_secs = 0.0;
        self.playback.is_playing = true;
        self.refresh_blurred_backdrop();
        self.gc_pending = true;

        self.audio.send(AudioCommand::LoadAndPlay {
            track_id: track.id,
            path: track.path,
            duration_secs: track.duration_secs,
        });
        self.push_mpris_update();
    }

    /// Démarre une nouvelle liste aléatoire sur `context` (ou toute la bibliothèque si vide)
    /// et lance son premier titre — Précédent et Suivant suivent ensuite cette liste exacte.
    pub fn start_shuffled_playback(&mut self, context: Vec<i64>) {
        let base = if context.is_empty() {
            self.all_track_ids.clone()
        } else {
            context
        };
        if base.is_empty() {
            return;
        }
        self.settings.shuffle = true;
        self.persist_settings();
        self.base_queue = base;
        self.queue = build_shuffled_queue(&self.base_queue, None);
        if let Some(&first_id) = self.queue.first() {
            self.play_track(first_id, None);
        }
    }

    pub fn play_or_resume(&mut self) {
        if self.playback.track_id.is_some() {
            self.audio.send(AudioCommand::Play);
        } else if let Some(id) = self.current_track_id.or_else(|| self.tracks.first().map(|t| t.id))
        {
            self.play_track(id, None);
        }
    }

    pub fn toggle_play(&mut self) {
        if self.playback.track_id.is_some() {
            self.audio.send(AudioCommand::TogglePlay);
        } else if let Some(id) = self.current_track_id.or_else(|| self.tracks.first().map(|t| t.id))
        {
            self.play_track(id, None);
        }
    }

    pub fn next_track(&mut self) {
        if self.queue.is_empty() {
            self.base_queue = self.all_track_ids.clone();
            self.queue = if self.settings.shuffle {
                build_shuffled_queue(&self.base_queue, self.current_track_id)
            } else {
                self.base_queue.clone()
            };
        }
        if self.queue.is_empty() {
            return;
        }
        let idx = self
            .current_track_id
            .and_then(|id| self.queue.iter().position(|&q| q == id))
            .unwrap_or(0);
        let next_idx = (idx + 1) % self.queue.len();
        let next_id = self.queue[next_idx];
        self.play_track(next_id, None);
    }

    pub fn prev_track(&mut self) {
        if self.playback.position_secs > 3.5 {
            self.seek_to(0.0);
            return;
        }
        if self.queue.is_empty() {
            self.base_queue = self.all_track_ids.clone();
            self.queue = if self.settings.shuffle {
                build_shuffled_queue(&self.base_queue, self.current_track_id)
            } else {
                self.base_queue.clone()
            };
        }
        if self.queue.is_empty() {
            return;
        }
        let idx = self
            .current_track_id
            .and_then(|id| self.queue.iter().position(|&q| q == id))
            .unwrap_or(0);
        let prev_idx = (idx + self.queue.len() - 1) % self.queue.len();
        let prev_id = self.queue[prev_idx];
        self.play_track(prev_id, None);
    }

    fn handle_track_finished(&mut self, finished_id: i64) {
        match self.settings.repeat {
            RepeatMode::One => {
                self.play_track(finished_id, None);
            }
            RepeatMode::All => {
                self.next_track();
            }
            RepeatMode::Off => {
                if let Some(pos) = self.queue.iter().position(|&id| id == finished_id)
                    && pos + 1 < self.queue.len()
                {
                    let next_id = self.queue[pos + 1];
                    self.play_track(next_id, None);
                }
            }
        }
    }

    pub fn seek_to(&mut self, secs: f64) {
        let max_dur = self
            .current_track()
            .map(|t| t.duration_secs)
            .unwrap_or(self.playback.duration_secs)
            .max(self.playback.duration_secs);
        let target = secs.clamp(0.0, max_dur.max(0.0));
        self.playback.position_secs = target;
        self.audio.send(AudioCommand::Seek(target));
    }

    pub fn set_volume(&mut self, vol: f32) {
        let v = vol.clamp(0.0, 1.0);
        self.settings.volume = v;
        self.playback.volume = v;
        if v > 0.0 && self.playback.muted {
            self.playback.muted = false;
            self.audio.send(AudioCommand::SetMuted(false));
        }
        self.audio.send(AudioCommand::SetVolume(v));
        self.persist_settings();
    }

    pub fn toggle_mute(&mut self) {
        let next = !self.playback.muted;
        self.playback.muted = next;
        self.audio.send(AudioCommand::SetMuted(next));
    }

    pub fn toggle_shuffle(&mut self) {
        self.settings.shuffle = !self.settings.shuffle;
        self.persist_settings();
        if self.base_queue.is_empty() {
            self.base_queue = if self.queue.is_empty() {
                self.all_track_ids.clone()
            } else {
                self.queue.clone()
            };
        }
        if self.settings.shuffle {
            self.queue = build_shuffled_queue(&self.base_queue, self.current_track_id);
        } else {
            self.queue = self.base_queue.clone();
        }
        self.show_toast(if self.settings.shuffle {
            "File mélangée (aléatoire activé)"
        } else {
            "Ordre d'origine rétabli"
        });
    }

    pub fn cycle_repeat(&mut self) {
        self.settings.repeat = self.settings.repeat.cycle();
        self.persist_settings();
        self.show_toast(self.settings.repeat.label());
    }

    // =========================================================================
    // FAVORIS & PLAYLISTS
    // =========================================================================

    pub fn toggle_favorite(&mut self, track_id: i64) {
        if let Some(track) = self.tracks.iter_mut().find(|t| t.id == track_id) {
            let next = !track.is_favorite;
            track.is_favorite = next;
            let _ = self.db.set_favorite(track_id, next);
        }
    }

    pub fn open_create_playlist_modal(&mut self) {
        self.modal = ModalState::CreatePlaylist {
            name: String::new(),
            description: String::new(),
        };
        self.active_input = ActiveInput::NewPlaylistName;
        self.modal_anim_epoch = self.modal_anim_epoch.wrapping_add(1);
    }

    pub fn submit_create_playlist(&mut self) {
        let (name, desc) = match &self.modal {
            ModalState::CreatePlaylist { name, description } => {
                (name.trim().to_string(), description.trim().to_string())
            }
            _ => return,
        };
        if name.is_empty() {
            self.show_toast("Veuillez saisir un nom pour la playlist");
            return;
        }
        match self.db.create_playlist(&name, &desc) {
            Ok(pl) => {
                let id = pl.id;
                self.playlists.push(pl);
                self.modal = ModalState::None;
                self.active_input = ActiveInput::None;
                self.active_view = ActiveView::PlaylistDetail(id);
                self.show_toast(format!("Playlist « {name} » créée"));
            }
            Err(err) => {
                self.show_toast(format!("Erreur création playlist : {err}"));
            }
        }
    }

    pub fn delete_playlist(&mut self, playlist_id: i64) {
        let name = self
            .playlists
            .iter()
            .find(|p| p.id == playlist_id)
            .map(|p| p.name.clone());
        if self.db.delete_playlist(playlist_id).is_ok() {
            self.playlists.retain(|p| p.id != playlist_id);
            if self.active_view == ActiveView::PlaylistDetail(playlist_id) {
                self.active_view = ActiveView::Playlists;
            }
            if let Some(n) = name {
                self.show_toast(format!("Playlist « {n} » supprimée"));
            }
        }
    }

    pub fn open_add_to_playlist_modal(&mut self, track_id: i64) {
        self.modal = ModalState::AddToPlaylist { track_id };
        self.active_input = ActiveInput::None;
        self.modal_anim_epoch = self.modal_anim_epoch.wrapping_add(1);
    }

    pub fn add_track_to_playlist(&mut self, playlist_id: i64, track_id: i64) {
        match self.db.add_track_to_playlist(playlist_id, track_id) {
            Ok(inserted) => {
                let pl_name = if let Some(pl) =
                    self.playlists.iter_mut().find(|p| p.id == playlist_id)
                {
                    if inserted && !pl.track_ids.contains(&track_id) {
                        pl.track_ids.push(track_id);
                    }
                    pl.name.clone()
                } else {
                    "la playlist".to_string()
                };
                self.modal = ModalState::None;
                self.show_toast(if inserted {
                    format!("Ajouté à « {pl_name} »")
                } else {
                    format!("Déjà présent dans « {pl_name} »")
                });
            }
            Err(err) => {
                self.show_toast(format!("Erreur : {err}"));
            }
        }
    }

    pub fn remove_track_from_playlist(&mut self, playlist_id: i64, track_id: i64) {
        if self
            .db
            .remove_track_from_playlist(playlist_id, track_id)
            .is_ok()
        {
            if let Some(pl) = self.playlists.iter_mut().find(|p| p.id == playlist_id) {
                pl.track_ids.retain(|&id| id != track_id);
            }
            self.show_toast("Morceau retiré de la playlist");
        }
    }

    // =========================================================================
    // PARAMÈTRES & BIBLIOTHÈQUE
    // =========================================================================

    pub fn set_theme(&mut self, theme: ThemeId) {
        self.settings.theme = theme;
        self.persist_settings();
        self.show_toast(format!("Thème « {} » activé", theme.display_name()));
    }

    pub fn set_accent(&mut self, accent: AccentPreset) {
        self.settings.accent = accent;
        self.persist_settings();
    }

    pub fn set_glass_opacity(&mut self, pct: u8) {
        self.settings.glass_opacity = pct.clamp(50, 96);
        self.persist_settings();
    }

    pub fn toggle_ambient_glow(&mut self) {
        self.settings.ambient_glow = !self.settings.ambient_glow;
        self.persist_settings();
    }

    pub fn set_density(&mut self, density: ListDensity) {
        self.settings.density = density;
        self.persist_settings();
    }

    pub fn set_font_scale(&mut self, scale: FontScale) {
        self.settings.font_scale = scale;
        self.persist_settings();
    }

    pub fn toggle_format_badges(&mut self) {
        self.settings.show_format_badges = !self.settings.show_format_badges;
        self.persist_settings();
    }

    pub fn toggle_gapless(&mut self) {
        self.settings.gapless = !self.settings.gapless;
        self.persist_settings();
    }

    pub fn toggle_resampling(&mut self) {
        self.settings.high_precision_resampling = !self.settings.high_precision_resampling;
        self.audio.send(AudioCommand::SetHighPrecisionResampling(
            self.settings.high_precision_resampling,
        ));
        self.persist_settings();
    }

    pub fn select_output_device(&mut self, device: Option<String>) {
        self.settings.output_device = device.clone();
        self.audio.send(AudioCommand::SetOutputDevice(device));
        self.persist_settings();
        self.show_toast("Périphérique audio mis à jour");
    }

    pub fn refresh_output_devices(&mut self) {
        self.output_devices = list_output_devices();
        self.show_toast(format!(
            "{} sorties audio détectées",
            self.output_devices.len()
        ));
    }

    pub fn toggle_watch_folders(&mut self) {
        self.settings.watch_folders = !self.settings.watch_folders;
        self.watcher
            .update_folders(&self.settings.library_folders, self.settings.watch_folders);
        self.persist_settings();
    }

    pub fn pick_and_add_folder(&mut self) {
        let Some(folder) = rfd::FileDialog::new()
            .set_title("Choisir un dossier de musique")
            .pick_folder()
        else {
            return;
        };
        if !self.settings.library_folders.contains(&folder) {
            self.settings.library_folders.push(folder.clone());
            self.persist_settings();
            self.watcher
                .update_folders(&self.settings.library_folders, self.settings.watch_folders);
            self.show_toast(format!("Indexation de {}…", folder.display()));
            self.trigger_rescan(true);
        } else {
            self.show_toast("Ce dossier est déjà dans votre bibliothèque");
        }
    }

    pub fn pick_and_add_files(&mut self) {
        let Some(files) = rfd::FileDialog::new()
            .set_title("Importer des fichiers audio")
            .add_filter("Fichiers audio", crate::audio::SUPPORTED_EXTENSIONS)
            .pick_files()
        else {
            return;
        };
        if files.is_empty() {
            return;
        }
        self.is_scanning = true;
        let db = self.db.clone();
        let tx = self.scan_tx.clone();
        self.show_toast(format!("Import de {} fichier(s)…", files.len()));
        std::thread::spawn(move || {
            let report = scan_single_files(&files, &db);
            let _ = tx.send(report);
        });
    }

    pub fn remove_library_folder(&mut self, index: usize) {
        if index >= self.settings.library_folders.len() {
            return;
        }
        let removed = self.settings.library_folders.remove(index);
        self.persist_settings();
        self.watcher
            .update_folders(&self.settings.library_folders, self.settings.watch_folders);
        let _ = self.db.remove_tracks_under_folder(&removed);
        self.reload_library_from_db();
        self.show_toast(format!("Dossier retiré : {}", removed.display()));
    }

    pub fn trigger_rescan(&mut self, announce_start: bool) {
        if self.is_scanning {
            return;
        }
        let folders = self.settings.library_folders.clone();
        if folders.is_empty() {
            if announce_start {
                self.show_toast("Ajoutez d'abord un dossier musical dans Paramètres");
            }
            return;
        }
        self.is_scanning = true;
        if announce_start {
            self.show_toast("Analyse de la bibliothèque en cours…");
        }
        let db = self.db.clone();
        let tx = self.scan_tx.clone();
        std::thread::spawn(move || {
            let report = scan_folders(&folders, &db);
            let _ = tx.send(report);
        });
    }

    pub fn navigate(&mut self, view: ActiveView) {
        let changed = self.active_view != view || !self.search_query.is_empty() || self.now_playing_open;
        self.search_query.clear();
        self.mobile_search_open = false;
        self.active_input = ActiveInput::None;
        self.now_playing_open = false;
        self.active_view = view;
        if changed {
            self.page_anim_epoch = self.page_anim_epoch.wrapping_add(1);
            self.gc_pending = true;
        }
    }

    // =========================================================================
    // CLAVIER & SAISIE TEXTE (UTF-8 complet + raccourcis globaux)
    // =========================================================================

    pub fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let mods = event.keystroke.modifiers;

        if (mods.control || mods.platform) && key.eq_ignore_ascii_case("k") {
            self.open_search(window);
            cx.notify();
            return;
        }

        if key == "escape" {
            if self.modal != ModalState::None {
                self.modal = ModalState::None;
                self.active_input = ActiveInput::None;
            } else if self.active_input == ActiveInput::QueueSearch {
                self.active_input = ActiveInput::None;
                if self.queue_search_query.is_empty() {
                    self.now_playing_mobile_queue = false;
                }
            } else if self.now_playing_mobile_queue {
                self.now_playing_mobile_queue = false;
                self.queue_search_query.clear();
            } else if self.now_playing_open {
                self.close_now_playing();
            } else if self.active_input != ActiveInput::None {
                self.active_input = ActiveInput::None;
                if self.search_query.is_empty() {
                    self.mobile_search_open = false;
                }
            } else if !self.search_query.is_empty() || self.mobile_search_open {
                self.search_query.clear();
                self.mobile_search_open = false;
            }
            cx.notify();
            return;
        }

        if self.active_input != ActiveInput::None {
            if key == "tab" && matches!(self.modal, ModalState::CreatePlaylist { .. }) {
                self.active_input = match self.active_input {
                    ActiveInput::NewPlaylistName => ActiveInput::NewPlaylistDesc,
                    _ => ActiveInput::NewPlaylistName,
                };
                cx.notify();
                return;
            }

            if key == "enter" {
                if matches!(self.modal, ModalState::CreatePlaylist { .. }) {
                    self.submit_create_playlist();
                    cx.notify();
                }
                return;
            }

            if (mods.control || mods.platform) && key.eq_ignore_ascii_case("v") {
                if let Some(clip) = cx.read_from_clipboard()
                    && let Some(text) = clip.text()
                {
                    let clean: String = text.chars().filter(|&c| c != '\n' && c != '\r').collect();
                    self.push_text_to_active_input(&clean);
                    cx.notify();
                }
                return;
            }

            if key == "backspace" {
                self.pop_char_from_active_input();
                cx.notify();
                return;
            }

            if !mods.control && !mods.platform && !mods.alt {
                if let Some(ch) = &event.keystroke.key_char {
                    if !ch.chars().all(|c| c.is_control()) {
                        self.push_text_to_active_input(ch);
                        cx.notify();
                    }
                } else if key == "space" {
                    self.push_text_to_active_input(" ");
                    cx.notify();
                }
            }
            return;
        }

        match key {
            "space" => {
                self.toggle_play();
                cx.notify();
            }
            "right" => {
                self.seek_to(self.playback.position_secs + 5.0);
                cx.notify();
            }
            "left" => {
                self.seek_to(self.playback.position_secs - 5.0);
                cx.notify();
            }
            "m" if !mods.control && !mods.platform => {
                self.toggle_mute();
                cx.notify();
            }
            _ => {}
        }
    }

    fn push_text_to_active_input(&mut self, text: &str) {
        match self.active_input {
            ActiveInput::Search => self.search_query.push_str(text),
            ActiveInput::QueueSearch => self.queue_search_query.push_str(text),
            ActiveInput::NewPlaylistName => {
                if let ModalState::CreatePlaylist { name, .. } = &mut self.modal {
                    name.push_str(text);
                }
            }
            ActiveInput::NewPlaylistDesc => {
                if let ModalState::CreatePlaylist { description, .. } = &mut self.modal {
                    description.push_str(text);
                }
            }
            ActiveInput::None => {}
        }
    }

    fn pop_char_from_active_input(&mut self) {
        match self.active_input {
            ActiveInput::Search => {
                self.search_query.pop();
            }
            ActiveInput::QueueSearch => {
                self.queue_search_query.pop();
            }
            ActiveInput::NewPlaylistName => {
                if let ModalState::CreatePlaylist { name, .. } = &mut self.modal {
                    name.pop();
                }
            }
            ActiveInput::NewPlaylistDesc => {
                if let ModalState::CreatePlaylist { description, .. } = &mut self.modal {
                    description.pop();
                }
            }
            ActiveInput::None => {}
        }
    }
}

impl Drop for SonydyApp {
    fn drop(&mut self) {
        self.audio.send(AudioCommand::Shutdown);
    }
}

impl Render for SonydyApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        render_shell(self, window, cx)
    }
}
