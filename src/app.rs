use crate::audio::{list_output_devices, AudioCommand, AudioEngine, PlaybackSnapshot};
use crate::integrations::{
    MprisBridge, MprisCommand, MprisStateUpdate, TrayBridge, TrayCommand, TrayStateUpdate,
};
use crate::library::artwork::resolve_display_artwork;
use crate::library::{scan_folders, scan_single_files, LibraryWatcher, ScanReport};
use crate::models::{
    AccentPreset, Album, AllTracksSort, AppSettings, CloseBehavior, FontScale, ListDensity,
    Playlist, RepeatMode, ThemeId, Track,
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
use std::ops::{Deref, DerefMut};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveView {
    Home,
    MostPlayed,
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
            ActiveView::MostPlayed => "Populaires",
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
    Metadata(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitAction {
    Quit,
    HideToTray,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundExit {
    ShowWindow,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CoreWindowSignal {
    None,
    ShowWindow,
    HideWindow,
    Quit,
}

/// Associe le titre d'un morceau à son compartiment alphabétique `#` ou `'A'..='Z'`
/// (gère les accents français courants : É/È/Ê → E, À/Â → A, Ç → C, etc.).
pub fn alpha_bucket(title: &str) -> char {
    let Some(first) = title.trim_start().chars().next() else {
        return '#';
    };
    let folded = match first.to_lowercase().next().unwrap_or(first) {
        'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'ö' | 'õ' | 'ø' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        other => other,
    };
    if folded.is_ascii_alphabetic() {
        folded.to_ascii_uppercase()
    } else {
        '#'
    }
}

fn alpha_sort_key(title: &str) -> (u8, String) {
    let bucket = alpha_bucket(title);
    let rank = if bucket.is_ascii_uppercase() {
        1 + (bucket as u8 - b'A')
    } else {
        0
    };
    (rank, title.trim_start().to_lowercase())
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlbumSort {
    Alpha,
    Artist,
    Year,
}

impl AlbumSort {
    pub const ALL: [Self; 3] = [Self::Alpha, Self::Artist, Self::Year];

    pub fn label(self) -> &'static str {
        match self {
            Self::Alpha => "A–Z",
            Self::Artist => "Artiste",
            Self::Year => "Année",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchFilter {
    Tracks,
    Albums,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Appearance,
    Audio,
    Library,
    Application,
}

impl SettingsTab {
    pub const ALL: [Self; 4] = [
        Self::Appearance,
        Self::Audio,
        Self::Library,
        Self::Application,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Appearance => "Apparence",
            Self::Audio => "Audio",
            Self::Library => "Bibliothèque",
            Self::Application => "Application",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndoAction {
    RestorePlaylistTrack { playlist_id: i64, track_id: i64 },
    RestoreLibraryFolder(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModalState {
    Titles {
        name: String,
        artist: bool,
        ids: Rc<Vec<i64>>,
    },
    Metadata {
        draft: Box<crate::library::metadata::Draft>,
        saving: bool,
    },
    None,
    CreatePlaylist {
        name: String,
        description: String,
        pending_track_id: Option<i64>,
    },
    EditPlaylist {
        playlist_id: i64,
        name: String,
        description: String,
    },
    ConfirmDeletePlaylist {
        playlist_id: i64,
        name: String,
        track_count: usize,
    },
    AddToPlaylist {
        track_id: i64,
    },
    Shortcuts,
    CloseConfirm {
        remember: bool,
    },
}

/// État persistant vivant en continu (fenêtre ouverte ET arrière-plan dans la barre système) :
/// moteur audio, MPRIS, icône système, bibliothèque SQLite, file de lecture et préférences.
pub struct SonydySession {
    pub db: Database,
    pub audio: AudioEngine,
    pub mpris: MprisBridge,
    pub tray: TrayBridge,
    pub watcher: LibraryWatcher,

    pub settings: AppSettings,
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub playlists: Vec<Playlist>,
    pub output_devices: Vec<String>,
    pub track_index: HashMap<i64, usize>,
    pub all_track_ids: Vec<i64>,
    pub most_played_ids: Vec<i64>,

    // Playback & Queue
    pub playback: PlaybackSnapshot,
    /// File ordonnée d'origine (contexte album / playlist / bibliothèque)
    pub base_queue: Vec<i64>,
    /// File active réellement jouée (identique à `base_queue` ou mélangée Fisher-Yates)
    pub queue: Vec<i64>,
    pub current_track_id: Option<i64>,
    pub playback_context_label: String,

    // État de navigation préservé entre masquage et réouverture
    pub active_view: ActiveView,
    pub now_playing_open: bool,
    pub is_compact_window: bool,
    pub sidebar_collapsed: bool,
    pub saved_window_size: (f32, f32),
    pub did_initial_scan: bool,

    // Derniers résumés envoyés à D-Bus pour éviter le bruit
    last_mpris_key: (Option<i64>, bool, u64),
    last_tray_state: TrayStateUpdate,
}

impl SonydySession {
    pub fn boot() -> Self {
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

        db.shrink_memory();

        let initial_tray = TrayStateUpdate {
            window_visible: true,
            ..Default::default()
        };
        let tray = TrayBridge::spawn(initial_tray.clone());

        let mut session = Self {
            db,
            audio,
            mpris,
            tray,
            watcher,
            settings,
            tracks,
            albums,
            playlists,
            output_devices,
            track_index: HashMap::new(),
            all_track_ids: Vec::new(),
            most_played_ids: Vec::new(),
            playback: PlaybackSnapshot::default(),
            base_queue: Vec::new(),
            queue: Vec::new(),
            current_track_id: None,
            playback_context_label: "Depuis « Tous les morceaux »".to_string(),
            active_view: ActiveView::Home,
            now_playing_open: false,
            is_compact_window: false,
            sidebar_collapsed: false,
            saved_window_size: (1240.0, 800.0),
            did_initial_scan: false,
            last_mpris_key: (None, false, 0),
            last_tray_state: initial_tray,
        };

        session.rebuild_indexes();
        session.base_queue = session.all_track_ids.clone();
        session.current_track_id = session.all_track_ids.first().copied();
        session.queue = if session.settings.shuffle {
            build_shuffled_queue(&session.base_queue, session.current_track_id)
        } else {
            session.base_queue.clone()
        };
        session.push_tray_update(true);
        session
    }

    pub fn shutdown_audio(&self) {
        self.audio.send(AudioCommand::Shutdown);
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

        // Vue « Accueil / Tous les morceaux » : tri par Nom, Lecture ou Durée (asc / desc)
        let mut all_order: Vec<usize> = (0..self.tracks.len()).collect();
        let sort_mode = self.settings.all_tracks_sort;
        all_order.sort_by(|&ia, &ib| {
            let a = &self.tracks[ia];
            let b = &self.tracks[ib];
            match sort_mode {
                AllTracksSort::AlphaAsc => alpha_sort_key(&a.title)
                    .cmp(&alpha_sort_key(&b.title))
                    .then_with(|| a.artist.to_lowercase().cmp(&b.artist.to_lowercase())),
                AllTracksSort::AlphaDesc => alpha_sort_key(&b.title)
                    .cmp(&alpha_sort_key(&a.title))
                    .then_with(|| b.artist.to_lowercase().cmp(&a.artist.to_lowercase())),
                AllTracksSort::PlaysDesc => b
                    .play_count
                    .cmp(&a.play_count)
                    .then_with(|| b.last_played_at.cmp(&a.last_played_at))
                    .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
                AllTracksSort::PlaysAsc => a
                    .play_count
                    .cmp(&b.play_count)
                    .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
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
        self.most_played_ids = played_order
            .into_iter()
            .map(|i| self.tracks[i].id)
            .collect();
    }

    pub fn set_all_tracks_sort(&mut self, sort: AllTracksSort) {
        self.settings.all_tracks_sort = sort;
        self.persist_settings();
        self.rebuild_indexes();
    }

    pub fn set_close_behavior(&mut self, behavior: CloseBehavior) {
        self.settings.close_behavior = behavior;
        self.persist_settings();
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
        self.db.shrink_memory();
        reclaim_unused_heap();
    }

    fn build_tray_state(&self, window_visible: bool) -> TrayStateUpdate {
        if let Some(track) = self.current_track() {
            TrayStateUpdate {
                title: track.title.clone(),
                artist: track.artist.clone(),
                has_track: true,
                is_playing: self.playback.is_playing,
                is_favorite: track.is_favorite,
                window_visible,
            }
        } else {
            TrayStateUpdate {
                has_track: false,
                window_visible,
                ..Default::default()
            }
        }
    }

    pub fn push_tray_update(&mut self, window_visible: bool) {
        let next = self.build_tray_state(window_visible);
        if next != self.last_tray_state {
            self.last_tray_state = next.clone();
            self.tray.push_update(next);
        }
    }

    pub(crate) fn push_mpris_update(&self) {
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

    fn poll_core_tick(&mut self, window_visible: bool) -> (bool, Option<String>, CoreWindowSignal) {
        let mut changed = false;
        let mut win_signal = CoreWindowSignal::None;

        let snap = self.audio.snapshot();
        let (finished_id, counted_id, err_msg) = self.audio.take_events();

        if snap.is_playing != self.playback.is_playing
            || snap.active_device != self.playback.active_device
            || (snap.position_secs - self.playback.position_secs).abs() >= 0.25
            || (snap.duration_secs - self.playback.duration_secs).abs() >= 0.1
            || snap.track_id != self.playback.track_id
            || snap.muted != self.playback.muted
            || (snap.volume - self.playback.volume).abs() >= 0.005
        {
            self.playback = snap;
            changed = true;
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
            changed = true;
        }

        if let Some(done_id) = finished_id {
            self.handle_track_finished(done_id);
            changed = true;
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
            changed = true;
        }

        for cmd in self.tray.drain_commands() {
            match cmd {
                TrayCommand::ShowWindow => {
                    win_signal = CoreWindowSignal::ShowWindow;
                }
                TrayCommand::HideWindow => {
                    win_signal = CoreWindowSignal::HideWindow;
                }
                TrayCommand::ToggleWindow => {
                    win_signal = if window_visible {
                        CoreWindowSignal::HideWindow
                    } else {
                        CoreWindowSignal::ShowWindow
                    };
                }
                TrayCommand::PlayPause => {
                    self.toggle_play();
                    changed = true;
                }
                TrayCommand::Next => {
                    self.next_track();
                    changed = true;
                }
                TrayCommand::Previous => {
                    self.prev_track();
                    changed = true;
                }
                TrayCommand::ToggleFavorite => {
                    if let Some(id) = self.current_track_id {
                        self.toggle_favorite(id);
                        changed = true;
                    }
                }
                TrayCommand::VolumeDelta(delta) => {
                    let step = if delta > 0 { 0.05 } else { -0.05 };
                    self.set_volume(self.settings.volume + step);
                    changed = true;
                }
                TrayCommand::Quit => {
                    win_signal = CoreWindowSignal::Quit;
                }
            }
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

        self.push_tray_update(window_visible);

        (changed, err_msg, win_signal)
    }

    /// Maintient Sonydy vivant sans fenêtre GPU (audio, MPRIS, barre système, enchaînement de pistes)
    /// jusqu'à ce que l'utilisateur rouvre la fenêtre ou quitte depuis la barre système.
    pub fn run_background_until_wake(&mut self) -> BackgroundExit {
        self.push_tray_update(false);
        self.db.shrink_memory();
        reclaim_unused_heap();

        let mut last_gc = Instant::now();
        loop {
            let (_, _, sig) = self.poll_core_tick(false);
            match sig {
                CoreWindowSignal::ShowWindow => return BackgroundExit::ShowWindow,
                CoreWindowSignal::Quit => return BackgroundExit::Quit,
                CoreWindowSignal::None | CoreWindowSignal::HideWindow => {}
            }

            if last_gc.elapsed() >= Duration::from_secs(30) {
                last_gc = Instant::now();
                self.db.shrink_memory();
                reclaim_unused_heap();
            }

            std::thread::sleep(Duration::from_millis(100));
        }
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
        self.playback_context_label = "File aléatoire".to_string();
        if let Some(&first_id) = self.queue.first() {
            self.play_track(first_id, None);
        }
    }

    pub fn play_or_resume(&mut self) {
        if self.playback.track_id.is_some() {
            self.audio.send(AudioCommand::Play);
        } else if let Some(id) = self
            .current_track_id
            .or_else(|| self.tracks.first().map(|t| t.id))
        {
            self.play_track(id, None);
        }
    }

    pub fn toggle_play(&mut self) {
        if self.playback.track_id.is_some() {
            self.audio.send(AudioCommand::TogglePlay);
        } else if let Some(id) = self
            .current_track_id
            .or_else(|| self.tracks.first().map(|t| t.id))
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

    pub fn toggle_favorite(&mut self, track_id: i64) {
        if let Some(track) = self.tracks.iter_mut().find(|t| t.id == track_id) {
            let next = !track.is_favorite;
            track.is_favorite = next;
            let _ = self.db.set_favorite(track_id, next);
        }
    }
}

pub struct SonydyApp {
    session: Option<SonydySession>,
    handoff: Arc<Mutex<Option<SonydySession>>>,
    exit_action: ExitAction,
    allow_window_close: bool,

    pub image_cache: Entity<LruImageCache>,
    pub disc_hover: Option<usize>,
    pub disc_leaving: Option<usize>,

    // UI Interactive state
    pub search_query: String,
    pub search_filter: SearchFilter,
    pub album_sort: AlbumSort,
    pub settings_tab: SettingsTab,
    pub queue_search_query: String,
    pub active_input: ActiveInput,
    pub now_playing_mobile_queue: bool,
    pub queue_panel_hidden: bool,
    pub modal: ModalState,
    pub is_scanning: bool,
    pub toast: Option<(String, Instant, Option<UndoAction>)>,

    // Window UX state
    pub last_titlebar_click: Option<Instant>,
    pub mobile_search_open: bool,
    pub queue_scroll_handle: UniformListScrollHandle,
    /// Tranche réellement visible `(start, end)` dans la file virtualisée (mise à jour au rendu)
    pub queue_visible_range: Rc<Cell<(usize, usize)>>,
    /// Poignée dédiée à la file d'attente latérale en mode grand écran (`LayoutMode::Wide`)
    pub library_queue_open: bool,
    pub library_queue_scroll_handle: UniformListScrollHandle,
    pub library_queue_visible_range: Rc<Cell<(usize, usize)>>,
    /// Liste virtualisée à hauteur variable de l'Accueil (en-tête scrollable + pistes)
    pub home_list_state: ListState,
    pub playlist_art: crate::ui::views::playlist_art::PlaylistArt,
    pub lyrics: crate::ui::views::lyrics::Lyrics,
    pub table_width: Cell<f32>,
    /// Signature `(nb_items, onglet, tri, layout)` pour ne réinitialiser `home_list_state` qu'au besoin
    pub home_list_sig: Cell<(usize, u8, u8, u8)>,
    /// État du rail alphabétique A–Z (actif uniquement pendant glisser/clic ou défilement en cours)
    pub home_alpha_dragging: bool,
    pub home_alpha_active_letter: Option<char>,
    pub home_scroll_active_until: Option<Instant>,
    /// Niveau visuel lissé `[0.0 ..= 1.0]` du rebond rythmique de la pochette en lecteur ouvert
    pub visual_beat: f32,
    pub halo: crate::ui::components::halo::Halo,
    pub waveform: Option<Rc<crate::audio::waveform::Envelope>>,
    waveform_track: Option<i64>,
    waveform_loading: bool,
    player_visible: bool,
    /// Redimensionnement libre du panneau File d'attente en cours
    pub queue_resizing: bool,
    /// Piste précédente connue par l'UI (pour purger ses textures `_sq` dès changement)
    last_art_track_id: Option<i64>,
    last_art_paths: Vec<PathBuf>,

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

    pub focus_handle: FocusHandle,
}

impl Deref for SonydyApp {
    type Target = SonydySession;

    fn deref(&self) -> &Self::Target {
        self.session
            .as_ref()
            .expect("SonydySession toujours présente tant que SonydyApp est actif")
    }
}

impl DerefMut for SonydyApp {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.session
            .as_mut()
            .expect("SonydySession toujours présente tant que SonydyApp est actif")
    }
}

impl Focusable for SonydyApp {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl SonydyApp {
    pub fn from_session(
        mut session: SonydySession,
        handoff: Arc<Mutex<Option<SonydySession>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (scan_tx, scan_rx) = mpsc::channel();
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window);

        let image_cache = LruImageCache::new(32, cx);
        let should_initial_scan =
            !session.did_initial_scan && !session.settings.library_folders.is_empty();
        session.did_initial_scan = true;
        session.push_tray_update(true);
        let init_track_id = session.current_track_id;
        let init_art_paths = collect_active_track_art_paths(&session);

        let app = Self {
            session: Some(session),
            handoff,
            exit_action: ExitAction::Quit,
            allow_window_close: false,
            image_cache,
            disc_hover: None,
            disc_leaving: None,
            search_query: String::new(),
            search_filter: SearchFilter::Tracks,
            album_sort: AlbumSort::Alpha,
            settings_tab: SettingsTab::Appearance,
            queue_search_query: String::new(),
            active_input: ActiveInput::None,
            now_playing_mobile_queue: false,
            queue_panel_hidden: false,
            modal: ModalState::None,
            is_scanning: false,
            toast: None,
            last_titlebar_click: None,
            mobile_search_open: false,
            queue_scroll_handle: UniformListScrollHandle::new(),
            queue_visible_range: Rc::new(Cell::new((0, 0))),
            library_queue_open: false,
            library_queue_scroll_handle: UniformListScrollHandle::new(),
            library_queue_visible_range: Rc::new(Cell::new((0, 0))),
            home_list_state: ListState::new(0, ListAlignment::Top, px(220.0)),
            playlist_art: Default::default(),
            lyrics: Default::default(),
            table_width: Cell::new(0.0),
            home_list_sig: Cell::new((0, 255, 255, 255)),
            home_alpha_dragging: false,
            home_alpha_active_letter: None,
            home_scroll_active_until: None,
            visual_beat: 0.0,
            halo: Default::default(),
            waveform: None,
            waveform_track: None,
            waveform_loading: false,
            player_visible: false,
            queue_resizing: false,
            last_art_track_id: init_track_id,
            last_art_paths: init_art_paths,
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
            focus_handle,
        };

        // Intercepte Alt+F4 / fermeture système pour appliquer le comportement choisi (modale / arrière-plan / quitter)
        let weak_close = cx.entity().downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            weak_close
                .update(cx, |this, cx| this.handle_window_should_close(window, cx))
                .unwrap_or(true)
        });

        // Observe les changements de taille / maximisation de fenêtre
        cx.observe_window_appearance(window, |_, window, _| {
            window.refresh();
        })
        .detach();

        // Purge différée du tas post-compilation Naga (1.2 s) puis rescan différé au 1er lancement (1.8 s)
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1200))
                .await;
            reclaim_unused_heap();
            if should_initial_scan {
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

        // Boucle périodique économique (5 Hz — aucun redessin à l'arrêt) avec accès à la fenêtre
        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                let keep_going = window_handle.update(cx, |_, window, cx| {
                    this.update(cx, |app, cx| {
                        app.tick(window, cx);
                    })
                });
                if keep_going.is_err() {
                    break;
                }
            }
        })
        .detach();

        // La vue agrandie suit la cadence de la maquette. Le dock se limite à 31 Hz.
        cx.spawn(async move |this, cx| {
            let mut last_frame = Instant::now();
            loop {
                let delay = this
                    .update(cx, |app, cx| {
                        let pulse_on = app.player_visible
                            && app.playback.is_playing
                            && app.settings.beat_pulse
                            && app.settings.ambient_glow;
                        if pulse_on {
                            let elapsed = last_frame.elapsed().as_secs_f32().min(0.05);
                            last_frame = Instant::now();
                            // La position du moteur avance plus souvent que celle du compteur affiché.
                            let snap = app.audio.snapshot();
                            let target = if snap.muted
                                || !snap.is_playing
                                || snap.track_id != app.current_track_id
                            {
                                0.
                            } else if let Some(wave) = app
                                .waveform
                                .as_ref()
                                .filter(|_| app.waveform_track == snap.track_id)
                            {
                                wave.level_at(snap.position_secs)
                            } else {
                                app.audio.beat_energy()
                            };
                            let prev = app.visual_beat;
                            let next = crate::audio::waveform::smooth(prev, target, elapsed);
                            app.visual_beat = if next < 0.003 { 0.0 } else { next };
                            if (app.visual_beat - prev).abs() >= 0.0025 {
                                cx.notify();
                            }
                            if app.now_playing_open { 16 } else { 32 }
                        } else {
                            if app.visual_beat > 0.0 {
                                app.visual_beat = 0.0;
                                cx.notify();
                            }
                            220
                        }
                    })
                    .ok();

                let Some(sleep_ms) = delay else {
                    break;
                };
                cx.background_executor()
                    .timer(Duration::from_millis(sleep_ms))
                    .await;
            }
        })
        .detach();

        app
    }

    // =========================================================================
    // FERMETURE FENÊTRE, MODALE DE CONFIRMATION & ARRIÈRE-PLAN
    // =========================================================================

    pub fn request_close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.settings.close_behavior {
            CloseBehavior::Ask => {
                self.modal = ModalState::CloseConfirm { remember: false };
                self.active_input = ActiveInput::None;
                self.modal_anim_epoch = self.modal_anim_epoch.wrapping_add(1);
                cx.notify();
            }
            CloseBehavior::KeepInBackground => {
                self.hide_to_background(window, cx);
            }
            CloseBehavior::Quit => {
                self.quit_completely(window, cx);
            }
        }
    }

    pub fn handle_window_should_close(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.allow_window_close {
            return true;
        }
        match self.settings.close_behavior {
            CloseBehavior::Ask => {
                self.modal = ModalState::CloseConfirm { remember: false };
                self.active_input = ActiveInput::None;
                self.modal_anim_epoch = self.modal_anim_epoch.wrapping_add(1);
                cx.notify();
                false
            }
            CloseBehavior::KeepInBackground => {
                self.prepare_hide_to_background(window);
                true
            }
            CloseBehavior::Quit => {
                self.exit_action = ExitAction::Quit;
                self.allow_window_close = true;
                true
            }
        }
    }

    pub fn confirm_close_choice(
        &mut self,
        keep_in_background: bool,
        remember: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if remember {
            let next = if keep_in_background {
                CloseBehavior::KeepInBackground
            } else {
                CloseBehavior::Quit
            };
            self.set_close_behavior(next);
        }
        if keep_in_background {
            self.hide_to_background(window, cx);
        } else {
            self.quit_completely(window, cx);
        }
    }

    fn prepare_hide_to_background(&mut self, window: &Window) {
        let vp = window.viewport_size();
        let w = f32::from(vp.width).clamp(380.0, 3840.0);
        let h = f32::from(vp.height).clamp(620.0, 2160.0);
        if let Some(session) = self.session.as_mut() {
            session.saved_window_size = (w, h);
            session.push_tray_update(false);
        }
        self.modal = ModalState::None;
        self.active_input = ActiveInput::None;
        self.exit_action = ExitAction::HideToTray;
        self.allow_window_close = true;
    }

    pub fn hide_to_background(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.prepare_hide_to_background(window);
        window.remove_window();
        cx.quit();
    }

    pub fn quit_completely(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = ModalState::None;
        self.active_input = ActiveInput::None;
        self.exit_action = ExitAction::Quit;
        self.allow_window_close = true;
        window.remove_window();
        cx.quit();
    }

    // =========================================================================
    // NAVIGATION & UI
    // =========================================================================

    pub fn open_now_playing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.now_playing_open {
            self.np_anim_epoch = self.np_anim_epoch.wrapping_add(1);
            if !self.sidebar_collapsed {
                self.sidebar_anim_epoch = self.sidebar_anim_epoch.wrapping_add(1);
            }
        }
        self.now_playing_open = true;
        self.gc_pending = true;
        self.scroll_queue_to_current();
        let mut keep = Vec::with_capacity(3);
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

    fn refresh_waveform(&mut self, cx: &mut Context<Self>) {
        if self.current_track_id == self.waveform_track {
            return;
        }
        self.waveform = None;
        self.visual_beat = 0.;
        self.waveform_track = None;
        if self.waveform_loading {
            return;
        }
        let Some(track) = self.current_track() else {
            return;
        };
        let (id, path, duration) = (track.id, track.path.clone(), track.duration_secs);
        self.waveform_loading = true;
        self.waveform_track = Some(id);
        cx.spawn(async move |this, cx| {
            // Attendre que le choix se stabilise pendant une rafale de « suivant ».
            cx.background_executor()
                .timer(Duration::from_millis(300))
                .await;
            let ready = this
                .update(cx, |app, _| {
                    app.current_track_id == Some(id) && app.player_visible
                })
                .unwrap_or(false);
            let wave = if ready {
                cx.background_executor()
                    .spawn(async move { crate::audio::waveform::analyze(&path, duration) })
                    .await
            } else {
                None
            };
            let _ = this.update(cx, |app, cx| {
                app.waveform_loading = false;
                if ready && app.current_track_id == Some(id) {
                    app.waveform = wave.map(Rc::new)
                } else {
                    app.waveform_track = None;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn visible_queue(&self) -> &[i64] {
        if self.queue.is_empty() {
            &self.all_track_ids
        } else {
            &self.queue
        }
    }

    pub fn remove_queued(&mut self, id: i64) {
        if self.current_track_id == Some(id) || self.visible_queue().len() <= 1 {
            self.show_toast("Le morceau en cours reste dans la file");
            return;
        }
        if self.queue.is_empty() {
            self.queue = self.all_track_ids.clone();
            self.base_queue = self.queue.clone();
        }
        self.queue.retain(|&tid| tid != id);
        self.base_queue.retain(|&tid| tid != id);
        self.show_toast("Morceau retiré de la file");
    }

    pub fn toggle_library_queue(&mut self) {
        self.library_queue_open = !self.library_queue_open;
        if self.library_queue_open {
            self.scroll_library_queue_to_current();
        }
    }

    pub fn toggle_queue_panel_hidden(&mut self) {
        self.queue_panel_hidden = !self.queue_panel_hidden;
    }

    pub fn open_shortcuts_modal(&mut self) {
        if self.modal == ModalState::Shortcuts {
            self.modal = ModalState::None;
        } else {
            self.modal = ModalState::Shortcuts;
            self.active_input = ActiveInput::None;
            self.modal_anim_epoch = self.modal_anim_epoch.wrapping_add(1);
        }
    }

    /// Fil d'Ariane clair pour la barre de titre (ex. « Albums › Nocturne 04 »).
    pub fn titlebar_breadcrumb(&self) -> String {
        if self.now_playing_open {
            return "En cours de lecture".to_string();
        }
        if !self.search_query.trim().is_empty() {
            return format!("Recherche · « {} »", self.search_query.trim());
        }
        match &self.active_view {
            ActiveView::AlbumDetail(key) => {
                if let Some(alb) = self.albums.iter().find(|a| a.key == *key) {
                    format!("Albums › {}", alb.title)
                } else {
                    "Albums".to_string()
                }
            }
            ActiveView::PlaylistDetail(id) => {
                if let Some(pl) = self.playlists.iter().find(|p| p.id == *id) {
                    format!("Playlists › {}", pl.name)
                } else {
                    "Playlists".to_string()
                }
            }
            other => other.title().to_string(),
        }
    }

    /// Albums triés selon `album_sort` (A–Z, Artiste ou Année décroissante).
    pub fn sorted_album_indices(&self) -> Vec<usize> {
        let mut out: Vec<_> = (0..self.albums.len()).collect();
        match self.album_sort {
            AlbumSort::Alpha => out.sort_by_cached_key(|&i| self.albums[i].title.to_lowercase()),
            AlbumSort::Artist => out.sort_by_cached_key(|&i| {
                let album = &self.albums[i];
                (album.artist.to_lowercase(), album.title.to_lowercase())
            }),
            AlbumSort::Year => out.sort_by_cached_key(|&i| {
                let album = &self.albums[i];
                (
                    std::cmp::Reverse(album.year.unwrap_or(0)),
                    album.title.to_lowercase(),
                )
            }),
        }
        out
    }

    /// Jusqu'à `limit` morceaux récents pour « Reprendre l'écoute » (triés par dernière écoute,
    /// puis nombre d'écoutes) — chaque tuile correspond à un morceau unique identifié par son ID.
    pub fn recent_tracks(&self, limit: usize) -> Vec<Track> {
        let mut scored: Vec<(i64, u64, usize)> = self
            .tracks
            .iter()
            .enumerate()
            .map(|(idx, t)| (t.last_played_at.unwrap_or(0), t.play_count, idx))
            .collect();
        scored.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| a.2.cmp(&b.2))
        });
        scored
            .into_iter()
            .take(limit)
            .map(|(_, _, idx)| self.tracks[idx].clone())
            .collect()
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

    /// Positionne la file d'attente de la bibliothèque sur le morceau actif.
    pub fn scroll_library_queue_to_current(&self) {
        let active_queue = if self.queue.is_empty() {
            &self.all_track_ids
        } else {
            &self.queue
        };
        if let Some(cur_id) = self.current_track_id
            && let Some(pos) = active_queue.iter().position(|&id| id == cur_id)
        {
            self.library_queue_scroll_handle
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
            if !self.sidebar_collapsed {
                self.sidebar_anim_epoch = self.sidebar_anim_epoch.wrapping_add(1);
            }
            self.page_anim_epoch = self.page_anim_epoch.wrapping_add(1);
            self.gc_pending = true;
        }
    }

    pub fn toggle_sidebar_collapsed(&mut self) {
        if self.now_playing_open {
            // En lecteur ouvert dans le shell, cliquer sur le bouton déplier ferme le lecteur
            // et rétablit le rail étendu.
            self.sidebar_collapsed = false;
            self.close_now_playing();
            return;
        }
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

    pub fn show_toast(&mut self, message: impl Into<String>) {
        self.toast = Some((message.into(), Instant::now(), None));
        self.toast_anim_epoch = self.toast_anim_epoch.wrapping_add(1);
    }

    pub fn show_toast_with_undo(&mut self, message: impl Into<String>, undo: UndoAction) {
        self.toast = Some((message.into(), Instant::now(), Some(undo)));
        self.toast_anim_epoch = self.toast_anim_epoch.wrapping_add(1);
    }

    pub fn trigger_undo(&mut self) {
        let Some((_, _, Some(action))) = self.toast.take() else {
            return;
        };
        match action {
            UndoAction::RestorePlaylistTrack {
                playlist_id,
                track_id,
            } => {
                if self.db.add_track_to_playlist(playlist_id, track_id).is_ok() {
                    if let Some(pl) = self.playlists.iter_mut().find(|p| p.id == playlist_id)
                        && !pl.track_ids.contains(&track_id)
                    {
                        pl.track_ids.push(track_id);
                    }
                    self.show_toast("Morceau restauré dans la playlist");
                }
            }
            UndoAction::RestoreLibraryFolder(folder) => {
                if !self.settings.library_folders.contains(&folder) {
                    {
                        let s = self.session.as_mut().unwrap();
                        s.settings.library_folders.push(folder.clone());
                        s.persist_settings();
                        s.watcher
                            .update_folders(&s.settings.library_folders, s.settings.watch_folders);
                    }
                    self.show_toast("Dossier restauré — indexation en cours…");
                    self.trigger_rescan(false);
                }
            }
        }
    }

    fn default_context_label_for_view(&self) -> String {
        if !self.search_query.trim().is_empty() {
            return format!("Recherche « {} »", self.search_query.trim());
        }
        match &self.active_view {
            ActiveView::Home => "Depuis « Tous les morceaux »".to_string(),
            ActiveView::MostPlayed => "Depuis « Populaires »".to_string(),
            ActiveView::Favorites => "Depuis « Favoris »".to_string(),
            ActiveView::AlbumDetail(key) => self
                .albums
                .iter()
                .find(|a| a.key == *key)
                .map(|a| format!("Depuis « {} »", a.title))
                .unwrap_or_else(|| "Depuis les albums".to_string()),
            ActiveView::PlaylistDetail(id) => self
                .playlists
                .iter()
                .find(|p| p.id == *id)
                .map(|p| format!("Depuis « {} »", p.name))
                .unwrap_or_else(|| "Depuis les playlists".to_string()),
            _ => "Depuis votre bibliothèque".to_string(),
        }
    }

    pub fn play_track(&mut self, track_id: i64, context_queue: Option<Vec<i64>>) {
        if context_queue.is_some() {
            let ctx_label = self.default_context_label_for_view();
            self.playback_context_label = ctx_label;
        }
        self.session
            .as_mut()
            .unwrap()
            .play_track(track_id, context_queue);
        self.gc_pending = true;
    }

    pub fn play_track_with_context(
        &mut self,
        track_id: i64,
        context_queue: Option<Vec<i64>>,
        context_label: impl Into<String>,
    ) {
        self.playback_context_label = context_label.into();
        self.session
            .as_mut()
            .unwrap()
            .play_track(track_id, context_queue);
        self.gc_pending = true;
    }

    pub fn toggle_shuffle(&mut self) {
        let enabled = {
            let s = self.session.as_mut().unwrap();
            s.settings.shuffle = !s.settings.shuffle;
            s.persist_settings();
            if s.base_queue.is_empty() {
                s.base_queue = if s.queue.is_empty() {
                    s.all_track_ids.clone()
                } else {
                    s.queue.clone()
                };
            }
            if s.settings.shuffle {
                s.queue = build_shuffled_queue(&s.base_queue, s.current_track_id);
            } else {
                s.queue = s.base_queue.clone();
            }
            s.settings.shuffle
        };
        self.show_toast(if enabled {
            "File mélangée (aléatoire activé)"
        } else {
            "Ordre d'origine rétabli"
        });
    }

    pub fn cycle_repeat(&mut self) {
        let label = {
            let s = self.session.as_mut().unwrap();
            s.settings.repeat = s.settings.repeat.cycle();
            s.persist_settings();
            s.settings.repeat.label()
        };
        self.show_toast(label);
    }

    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (mut needs_redraw, err_msg, win_signal) =
            self.session.as_mut().unwrap().poll_core_tick(true);

        if let Some(err) = err_msg {
            self.show_toast(err);
            needs_redraw = true;
        }

        // Remplacement mémoire strict : dès que le morceau actif change, on évince les
        // textures lourdes (`_sq.jpg`) du morceau précédent qui ne correspondent plus.
        if self.current_track_id != self.last_art_track_id {
            let new_paths = collect_active_track_art_paths(self.session.as_ref().unwrap());
            let stale: Vec<PathBuf> = self
                .last_art_paths
                .iter()
                .filter(|p| !new_paths.contains(*p))
                .cloned()
                .collect();
            if !stale.is_empty() {
                self.image_cache.update(cx, |cache, cx| {
                    cache.evict_paths(&stale, window, cx);
                });
                self.gc_pending = true;
            }
            self.last_art_track_id = self.current_track_id;
            self.last_art_paths = new_paths;
        }

        match win_signal {
            CoreWindowSignal::HideWindow => {
                self.hide_to_background(window, cx);
                return;
            }
            CoreWindowSignal::ShowWindow => {
                window.activate_window();
                cx.activate(true);
            }
            CoreWindowSignal::Quit => {
                self.quit_completely(window, cx);
                return;
            }
            CoreWindowSignal::None => {}
        }

        while let Ok(report) = self.scan_rx.try_recv() {
            self.is_scanning = false;
            self.reload_library_from_db();
            if report.added_or_updated > 0 || report.removed > 0 {
                let total = self.tracks.len();
                self.show_toast(format!(
                    "Bibliothèque synchronisée : {total} titres ({} nouveaux, {} retirés)",
                    report.added_or_updated, report.removed
                ));
            }
            needs_redraw = true;
        }

        if self.settings.watch_folders && !self.is_scanning && self.watcher.take_dirty() {
            self.trigger_rescan(false);
            needs_redraw = true;
        }

        if let Some(until) = self.home_scroll_active_until
            && Instant::now() >= until
        {
            self.home_scroll_active_until = None;
            needs_redraw = true;
        }

        if let Some((_, created, ref undo)) = self.toast {
            let ttl = if undo.is_some() { 5500 } else { 3600 };
            if created.elapsed() > Duration::from_millis(ttl) {
                self.toast = None;
                needs_redraw = true;
            }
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

    // =========================================================================
    // PLAYLISTS
    // =========================================================================

    pub fn open_create_playlist_modal(&mut self) {
        self.modal = ModalState::CreatePlaylist {
            name: String::new(),
            description: String::new(),
            pending_track_id: None,
        };
        self.active_input = ActiveInput::NewPlaylistName;
        self.modal_anim_epoch = self.modal_anim_epoch.wrapping_add(1);
    }

    /// Ouvre la création de playlist depuis « Ajouter aux playlists » en conservant le morceau
    /// afin qu'il soit automatiquement ajouté à la playlist créée.
    pub fn open_create_playlist_with_track(&mut self, track_id: i64) {
        self.modal = ModalState::CreatePlaylist {
            name: String::new(),
            description: String::new(),
            pending_track_id: Some(track_id),
        };
        self.active_input = ActiveInput::NewPlaylistName;
        self.modal_anim_epoch = self.modal_anim_epoch.wrapping_add(1);
    }

    pub fn open_edit_playlist_modal(&mut self, playlist_id: i64) {
        let Some(pl) = self.playlists.iter().find(|p| p.id == playlist_id).cloned() else {
            return;
        };
        self.modal = ModalState::EditPlaylist {
            playlist_id,
            name: pl.name,
            description: pl.description,
        };
        self.active_input = ActiveInput::NewPlaylistName;
        self.modal_anim_epoch = self.modal_anim_epoch.wrapping_add(1);
    }

    pub fn open_delete_playlist_confirm(&mut self, playlist_id: i64) {
        let Some(pl) = self.playlists.iter().find(|p| p.id == playlist_id) else {
            return;
        };
        self.modal = ModalState::ConfirmDeletePlaylist {
            playlist_id,
            name: pl.name.clone(),
            track_count: pl.track_ids.len(),
        };
        self.active_input = ActiveInput::None;
        self.modal_anim_epoch = self.modal_anim_epoch.wrapping_add(1);
    }

    pub fn submit_create_playlist(&mut self) {
        match self.modal.clone() {
            ModalState::CreatePlaylist {
                name,
                description,
                pending_track_id,
            } => {
                let name = name.trim().to_string();
                let desc = description.trim().to_string();
                if name.is_empty() {
                    self.show_toast("Veuillez saisir un nom pour la playlist");
                    return;
                }
                match self.db.create_playlist(&name, &desc) {
                    Ok(mut pl) => {
                        let id = pl.id;
                        let mut added_track = false;
                        if let Some(tid) = pending_track_id
                            && self.db.add_track_to_playlist(id, tid).unwrap_or(false)
                        {
                            pl.track_ids.push(tid);
                            added_track = true;
                        }
                        self.playlists.push(pl);
                        self.modal = ModalState::None;
                        self.active_input = ActiveInput::None;
                        if added_track {
                            self.show_toast(format!("Playlist « {name} » créée et morceau ajouté"));
                        } else {
                            self.active_view = ActiveView::PlaylistDetail(id);
                            self.show_toast(format!("Playlist « {name} » créée"));
                        }
                    }
                    Err(err) => {
                        self.show_toast(format!("Erreur création playlist : {err}"));
                    }
                }
            }
            ModalState::EditPlaylist {
                playlist_id,
                name,
                description,
            } => {
                let name = name.trim().to_string();
                let desc = description.trim().to_string();
                if name.is_empty() {
                    self.show_toast("Veuillez saisir un nom pour la playlist");
                    return;
                }
                match self.db.update_playlist(playlist_id, &name, &desc) {
                    Ok(()) => {
                        if let Some(pl) = self.playlists.iter_mut().find(|p| p.id == playlist_id) {
                            pl.name = name.clone();
                            pl.description = desc;
                        }
                        self.modal = ModalState::None;
                        self.active_input = ActiveInput::None;
                        self.show_toast(format!("Playlist « {name} » mise à jour"));
                    }
                    Err(err) => {
                        self.show_toast(format!("Erreur modification playlist : {err}"));
                    }
                }
            }
            _ => {}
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
            if matches!(self.modal, ModalState::ConfirmDeletePlaylist { .. }) {
                self.modal = ModalState::None;
            }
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

    /// Ajoute ou retire un morceau d'une playlist sans fermer la fenêtre (multi-sélection fluide).
    pub fn toggle_track_in_playlist(&mut self, playlist_id: i64, track_id: i64) {
        let already = self
            .playlists
            .iter()
            .find(|p| p.id == playlist_id)
            .is_some_and(|p| p.track_ids.contains(&track_id));
        if already {
            if self
                .db
                .remove_track_from_playlist(playlist_id, track_id)
                .is_ok()
            {
                if let Some(pl) = self.playlists.iter_mut().find(|p| p.id == playlist_id) {
                    pl.track_ids.retain(|&id| id != track_id);
                }
            }
        } else if let Ok(inserted) = self.db.add_track_to_playlist(playlist_id, track_id)
            && inserted
            && let Some(pl) = self.playlists.iter_mut().find(|p| p.id == playlist_id)
            && !pl.track_ids.contains(&track_id)
        {
            pl.track_ids.push(track_id);
        }
    }

    pub fn remove_track_from_playlist(&mut self, playlist_id: i64, track_id: i64) {
        let track_title = self
            .track_by_id(track_id)
            .map(|t| t.title.clone())
            .unwrap_or_else(|| "Morceau".to_string());
        if self
            .db
            .remove_track_from_playlist(playlist_id, track_id)
            .is_ok()
        {
            if let Some(pl) = self.playlists.iter_mut().find(|p| p.id == playlist_id) {
                pl.track_ids.retain(|&id| id != track_id);
            }
            self.show_toast_with_undo(
                format!("« {track_title} » retiré de la playlist"),
                UndoAction::RestorePlaylistTrack {
                    playlist_id,
                    track_id,
                },
            );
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

    pub fn toggle_beat_pulse(&mut self) {
        self.settings.beat_pulse = !self.settings.beat_pulse;
        if !self.settings.beat_pulse {
            self.visual_beat = 0.0;
        }
        self.persist_settings();
    }

    /// Largeur effective du panneau File d'attente sur grand écran (adaptative ou redimensionnée).
    pub fn effective_queue_panel_width(&self, stage_w: f32) -> f32 {
        let max_w = (stage_w * 0.56).clamp(320.0, 680.0);
        let min_w = 280.0f32.min(max_w);
        let default_w = (stage_w * 0.30).clamp(360.0, 500.0);
        self.settings
            .queue_panel_width
            .unwrap_or(default_w)
            .clamp(min_w, max_w)
    }

    pub fn set_queue_panel_width(&mut self, width: f32, stage_w: f32) {
        let max_w = (stage_w * 0.56).clamp(320.0, 680.0);
        let clamped = width.clamp(280.0f32.min(max_w), max_w).round();
        self.settings.queue_panel_width = Some(clamped);
    }

    pub fn persist_queue_panel_width(&self) {
        self.persist_settings();
    }

    pub fn reset_queue_panel_width(&mut self) {
        self.settings.queue_panel_width = None;
        self.persist_settings();
    }

    /// Résumé élégant pour le pied du rail latéral (ex. `992 titres · FLAC · OPUS · MP3`).
    pub fn library_formats_summary(&self) -> String {
        if self.is_scanning {
            return "Analyse de la bibliothèque…".to_string();
        }
        if self.tracks.is_empty() {
            return "Ajouter un dossier musical".to_string();
        }
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for t in &self.tracks {
            if !t.format.is_empty() {
                *counts.entry(t.format.as_str()).or_insert(0) += 1;
            }
        }
        let mut top: Vec<(&str, usize)> = counts.into_iter().collect();
        top.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        let formats: Vec<&str> = top.into_iter().take(3).map(|(f, _)| f).collect();
        if formats.is_empty() {
            format!("{} titres", self.tracks.len())
        } else {
            format!("{} titres · {}", self.tracks.len(), formats.join(" · "))
        }
    }

    pub fn set_density(&mut self, density: ListDensity) {
        self.settings.density = density;
        self.persist_settings();
    }

    pub fn set_font_scale(&mut self, scale: FontScale) {
        self.settings.font_scale = scale;
        self.persist_settings();
    }

    pub fn toggle_play_counts(&mut self) {
        self.settings.show_play_counts = !self.settings.show_play_counts;
        self.persist_settings();
    }

    pub fn toggle_format_badges(&mut self) {
        self.settings.show_format_badges = !self.settings.show_format_badges;
        self.persist_settings();
    }

    pub fn toggle_resampling(&mut self) {
        let next = !self.settings.high_precision_resampling;
        self.settings.high_precision_resampling = next;
        self.audio
            .send(AudioCommand::SetHighPrecisionResampling(next));
        self.persist_settings();
    }

    pub fn select_output_device(&mut self, device: Option<String>) {
        self.settings.output_device = device.clone();
        self.audio.send(AudioCommand::SetOutputDevice(device));
        self.persist_settings();
    }

    pub fn refresh_output_devices(&mut self) {
        self.output_devices = list_output_devices();
        let n = self.output_devices.len();
        self.show_toast(format!("{n} sorties audio détectées"));
    }

    pub fn toggle_watch_folders(&mut self) {
        let s = self.session.as_mut().unwrap();
        s.settings.watch_folders = !s.settings.watch_folders;
        s.watcher
            .update_folders(&s.settings.library_folders, s.settings.watch_folders);
        s.persist_settings();
    }

    pub fn pick_and_add_folder(&mut self) {
        let Some(folder) = rfd::FileDialog::new()
            .set_title("Choisir un dossier de musique")
            .pick_folder()
        else {
            return;
        };
        if !self.settings.library_folders.contains(&folder) {
            {
                let s = self.session.as_mut().unwrap();
                s.settings.library_folders.push(folder.clone());
                s.persist_settings();
                s.watcher
                    .update_folders(&s.settings.library_folders, s.settings.watch_folders);
            }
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
        let removed = {
            let s = self.session.as_mut().unwrap();
            let removed = s.settings.library_folders.remove(index);
            s.persist_settings();
            s.watcher
                .update_folders(&s.settings.library_folders, s.settings.watch_folders);
            let _ = s.db.remove_tracks_under_folder(&removed);
            s.reload_library_from_db();
            removed
        };
        self.show_toast_with_undo(
            format!("Dossier retiré : {}", removed.display()),
            UndoAction::RestoreLibraryFolder(removed),
        );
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
        let was_np = self.now_playing_open;
        let changed = self.active_view != view || !self.search_query.is_empty() || was_np;
        self.search_query.clear();
        self.mobile_search_open = false;
        self.active_input = ActiveInput::None;
        self.now_playing_open = false;
        self.now_playing_mobile_queue = false;
        self.active_view = view;
        self.disc_hover = None;
        self.disc_leaving = None;
        if was_np && !self.sidebar_collapsed {
            self.sidebar_anim_epoch = self.sidebar_anim_epoch.wrapping_add(1);
        }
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

        if matches!(self.modal, ModalState::Metadata { saving: true, .. }) {
            return;
        }
        if let ActiveInput::Metadata(i) = self.active_input {
            if let ModalState::Metadata { draft, .. } = &mut self.modal {
                if key == "tab" {
                    draft.selected = false;
                    self.active_input =
                        ActiveInput::Metadata((i + if mods.shift { 7 } else { 1 }) % 8);
                    cx.notify();
                    return;
                }
                if (mods.control || mods.platform) && key.eq_ignore_ascii_case("a") {
                    draft.selected = true;
                    cx.notify();
                    return;
                }
                if key == "delete" && draft.selected {
                    draft.values[i].clear();
                    draft.selected = false;
                    cx.notify();
                    return;
                }
            }
        }
        if self.modal == ModalState::None
            && (mods.control || mods.platform)
            && key.eq_ignore_ascii_case("k")
        {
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
            } else if self.library_queue_open {
                self.library_queue_open = false;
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

        if key == "tab" && self.active_input == ActiveInput::None && self.modal == ModalState::None
        {
            if mods.shift {
                window.focus_prev();
            } else {
                window.focus_next();
            }
            cx.notify();
            return;
        }

        if self.active_input != ActiveInput::None {
            if key == "tab"
                && matches!(
                    self.modal,
                    ModalState::CreatePlaylist { .. } | ModalState::EditPlaylist { .. }
                )
            {
                self.active_input = match self.active_input {
                    ActiveInput::NewPlaylistName => ActiveInput::NewPlaylistDesc,
                    _ => ActiveInput::NewPlaylistName,
                };
                cx.notify();
                return;
            }

            if key == "enter" {
                if matches!(
                    self.modal,
                    ModalState::CreatePlaylist { .. } | ModalState::EditPlaylist { .. }
                ) {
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

        if event.keystroke.key_char.as_deref() == Some("?") && !mods.control && !mods.platform {
            self.open_shortcuts_modal();
            cx.notify();
            return;
        }

        match key {
            "space" => {
                self.toggle_play();
                cx.notify();
            }
            "right" if mods.shift => {
                self.next_track();
                cx.notify();
            }
            "left" if mods.shift => {
                self.prev_track();
                cx.notify();
            }
            "right" => {
                let target = self.playback.position_secs + 5.0;
                self.seek_to(target);
                cx.notify();
            }
            "left" => {
                let target = self.playback.position_secs - 5.0;
                self.seek_to(target);
                cx.notify();
            }
            "up" => {
                let next_vol = self.settings.volume + 0.05;
                self.set_volume(next_vol);
                cx.notify();
            }
            "down" => {
                let next_vol = self.settings.volume - 0.05;
                self.set_volume(next_vol);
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
            ActiveInput::Metadata(i) => {
                if let ModalState::Metadata { draft, .. } = &mut self.modal {
                    if draft.selected {
                        draft.values[i].clear();
                        draft.selected = false;
                    }
                    draft.values[i].push_str(text);
                }
            }
            ActiveInput::Search => self.search_query.push_str(text),
            ActiveInput::QueueSearch => self.queue_search_query.push_str(text),
            ActiveInput::NewPlaylistName => match &mut self.modal {
                ModalState::CreatePlaylist { name, .. } | ModalState::EditPlaylist { name, .. } => {
                    name.push_str(text)
                }
                _ => {}
            },
            ActiveInput::NewPlaylistDesc => match &mut self.modal {
                ModalState::CreatePlaylist { description, .. }
                | ModalState::EditPlaylist { description, .. } => description.push_str(text),
                _ => {}
            },
            ActiveInput::None => {}
        }
    }

    fn pop_char_from_active_input(&mut self) {
        match self.active_input {
            ActiveInput::Metadata(i) => {
                if let ModalState::Metadata { draft, .. } = &mut self.modal {
                    if draft.selected {
                        draft.values[i].clear();
                        draft.selected = false;
                    } else {
                        draft.values[i].pop();
                    }
                }
            }
            ActiveInput::Search => {
                self.search_query.pop();
            }
            ActiveInput::QueueSearch => {
                self.queue_search_query.pop();
            }
            ActiveInput::NewPlaylistName => match &mut self.modal {
                ModalState::CreatePlaylist { name, .. } | ModalState::EditPlaylist { name, .. } => {
                    name.pop();
                }
                _ => {}
            },
            ActiveInput::NewPlaylistDesc => match &mut self.modal {
                ModalState::CreatePlaylist { description, .. }
                | ModalState::EditPlaylist { description, .. } => {
                    description.pop();
                }
                _ => {}
            },
            ActiveInput::None => {}
        }
    }
}

impl Drop for SonydyApp {
    fn drop(&mut self) {
        if let Some(session) = self.session.take() {
            match self.exit_action {
                ExitAction::HideToTray => {
                    if let Ok(mut guard) = self.handoff.lock() {
                        *guard = Some(session);
                    }
                }
                ExitAction::Quit => {
                    session.shutdown_audio();
                }
            }
        }
    }
}

impl Render for SonydyApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.image_cache
            .update(cx, |cache, cx| cache.begin_frame(window, cx));
        let wide =
            crate::ui::layout::LayoutMode::from_width(window.viewport_size().width).is_wide();
        self.player_visible = self.now_playing_open
            || (wide
                && (self.active_view != ActiveView::Settings || !self.search_query.is_empty()));
        let show_wave = self.player_visible;
        self.player_visible |= self.active_view != ActiveView::Settings && !self.mobile_search_open;
        if show_wave
            || (self.player_visible && self.settings.beat_pulse && self.settings.ambient_glow)
        {
            self.refresh_waveform(cx);
        }
        self.refresh_halo(window, cx);
        self.refresh_lyrics(cx);
        self.refresh_playlist_art(window, cx);
        render_shell(self, window, cx)
    }
}

fn collect_active_track_art_paths(session: &SonydySession) -> Vec<PathBuf> {
    let mut paths = Vec::with_capacity(2);
    if let Some(art) = session
        .current_track()
        .and_then(|t| t.artwork_path.as_deref())
        && let Some(sq) = resolve_display_artwork(art, true)
    {
        paths.push(sq);
    }
    paths
}
