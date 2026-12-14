//! Icône système native Linux (`org.kde.StatusNotifierItem` + `com.canonical.dbusmenu`)
//! et activation mono-instance D-Bus (`io.github.LambertMondo.Sonydy`).
//!
//! 100 % Rust pur via `zbus` (déjà compilé par `mpris-server`) : zéro dépendance GTK/C,
//! ~0 Mo de RAM additionnelle, compatible GNOME AppIndicator, KDE Plasma, Waybar et XFCE.

use std::sync::mpsc::{self, Receiver, Sender};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayCommand {
    ShowWindow,
    HideWindow,
    ToggleWindow,
    PlayPause,
    Next,
    Previous,
    ToggleFavorite,
    VolumeDelta(i32),
    Quit,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrayStateUpdate {
    pub title: String,
    pub artist: String,
    pub has_track: bool,
    pub is_playing: bool,
    pub is_favorite: bool,
    pub window_visible: bool,
}

#[cfg(target_os = "linux")]
enum TrayControl {
    Update(TrayStateUpdate),
    Shutdown,
}

pub struct TrayBridge {
    #[cfg(target_os = "linux")]
    control_tx: Option<Sender<TrayControl>>,
    cmd_rx: Receiver<TrayCommand>,
}

impl TrayBridge {
    #[cfg(target_os = "linux")]
    pub fn spawn(initial: TrayStateUpdate) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<TrayCommand>();
        let (control_tx, control_rx) = mpsc::channel::<TrayControl>();

        std::thread::Builder::new()
            .name("sonydy-tray".to_string())
            .spawn(move || {
                futures_lite::future::block_on(run_tray_loop(initial, cmd_tx, control_rx));
            })
            .ok();

        Self {
            control_tx: Some(control_tx),
            cmd_rx,
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub fn spawn(_initial: TrayStateUpdate) -> Self {
        let (_cmd_tx, cmd_rx) = mpsc::channel::<TrayCommand>();
        Self { cmd_rx }
    }

    pub fn push_update(&self, update: TrayStateUpdate) {
        #[cfg(target_os = "linux")]
        if let Some(tx) = &self.control_tx {
            let _ = tx.send(TrayControl::Update(update));
        }
        #[cfg(not(target_os = "linux"))]
        let _ = update;
    }

    pub fn drain_commands(&self) -> Vec<TrayCommand> {
        let mut cmds = Vec::new();
        while let Ok(cmd) = self.cmd_rx.try_recv() {
            cmds.push(cmd);
        }
        cmds
    }
}

impl Drop for TrayBridge {
    fn drop(&mut self) {
        #[cfg(target_os = "linux")]
        if let Some(tx) = self.control_tx.take() {
            let _ = tx.send(TrayControl::Shutdown);
        }
    }
}

/// Si une instance de Sonydy tourne déjà (en arrière-plan ou au premier plan), lui demande
/// d'afficher sa fenêtre via D-Bus et retourne `true` afin d'éviter un doublon de processus.
#[cfg(target_os = "linux")]
pub fn try_activate_existing_instance() -> bool {
    futures_lite::future::block_on(async {
        let Ok(conn) = zbus::Connection::session().await else {
            return false;
        };
        let Ok(proxy) = zbus::Proxy::new(
            &conn,
            crate::integrations::desktop::APP_ID,
            "/io/github/LambertMondo/Sonydy",
            crate::integrations::desktop::APP_ID,
        )
        .await
        else {
            return false;
        };
        proxy.call_method("Raise", &()).await.is_ok()
    })
}

#[cfg(not(target_os = "linux"))]
pub fn try_activate_existing_instance() -> bool {
    false
}

/// Génère une icône ARGB32 (network byte order) du disque vinyle Sonydy pour les hôtes
/// StatusNotifier qui lisent `IconPixmap` en complément d'`IconName`.
pub fn render_tray_icon_argb32(size: i32) -> Vec<u8> {
    let n = size.max(1) as usize;
    let mut data = vec![0u8; n * n * 4];
    let half = size as f32 * 0.5;
    let rad_outer = size as f32 * 0.44;
    let rad_ring = size as f32 * 0.30;
    let ring_w = (size as f32 * 0.068).max(1.4);

    for y in 0..n {
        for x in 0..n {
            let fx = x as f32 + 0.5 - half;
            let fy = y as f32 + 0.5 - half;
            let dist = (fx * fx + fy * fy).sqrt();

            // Fond arrondi (squircle doux)
            let box_r = rad_outer * 0.56;
            let qx = (fx.abs() - (rad_outer - box_r)).max(0.0);
            let qy = (fy.abs() - (rad_outer - box_r)).max(0.0);
            let sd_box = (qx * qx + qy * qy).sqrt() - box_r;
            let bg_alpha = (0.5 - sd_box).clamp(0.0, 1.0);

            if bg_alpha <= 0.001 {
                continue;
            }

            // Dégradé sombre obsidienne (#262129 -> #121015)
            let t = ((fx + fy) / (size as f32 * 0.9) + 0.5).clamp(0.0, 1.0);
            let mut r = 38.0 * (1.0 - t) + 18.0 * t;
            let mut g = 33.0 * (1.0 - t) + 16.0 * t;
            let mut b = 41.0 * (1.0 - t) + 21.0 * t;

            // Anneau vinyle caramel-crème (#F2DEC2 -> #C97A4B)
            let ring_cov = (1.0 - ((dist - rad_ring).abs() - ring_w * 0.5).max(0.0)).clamp(0.0, 1.0);
            if ring_cov > 0.0 {
                let rr = 244.0 * (1.0 - t) + 196.0 * t;
                let rg = 222.0 * (1.0 - t) + 122.0 * t;
                let rb = 194.0 * (1.0 - t) + 75.0 * t;
                r = r * (1.0 - ring_cov) + rr * ring_cov;
                g = g * (1.0 - ring_cov) + rg * ring_cov;
                b = b * (1.0 - ring_cov) + rb * ring_cov;
            }

            // Triangle lecture central crème (#F7EFE3)
            let tri_x = fx / (size as f32 * 0.16);
            let tri_y = fy / (size as f32 * 0.16);
            let in_tri = tri_x >= -0.45
                && tri_x <= 0.85
                && tri_y.abs() <= (0.85 - tri_x) * 0.62;
            if in_tri {
                r = 247.0;
                g = 239.0;
                b = 227.0;
            }

            let idx = (y * n + x) * 4;
            data[idx] = (bg_alpha * 255.0).round() as u8;
            data[idx + 1] = r.clamp(0.0, 255.0).round() as u8;
            data[idx + 2] = g.clamp(0.0, 255.0).round() as u8;
            data[idx + 3] = b.clamp(0.0, 255.0).round() as u8;
        }
    }
    data
}

#[cfg(target_os = "linux")]
mod linux_sni {
    use super::{render_tray_icon_argb32, TrayCommand, TrayControl, TrayStateUpdate};
    use crate::integrations::desktop;
    use std::collections::HashMap;
    use std::sync::mpsc::{Receiver, Sender};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use zbus::interface;
    use zbus::object_server::SignalEmitter;
    use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

    const ITEM_PATH: &str = "/StatusNotifierItem";
    const MENU_PATH: &str = "/MenuBar";
    const INSTANCE_PATH: &str = "/io/github/LambertMondo/Sonydy";

    const ID_NOW_PLAYING: i32 = 1;
    const ID_SEP_1: i32 = 2;
    const ID_TOGGLE_WIN: i32 = 3;
    const ID_SEP_2: i32 = 4;
    const ID_PLAY_PAUSE: i32 = 5;
    const ID_NEXT: i32 = 6;
    const ID_PREV: i32 = 7;
    const ID_FAVORITE: i32 = 8;
    const ID_SEP_3: i32 = 9;
    const ID_QUIT: i32 = 10;

    type PixmapEntry = (i32, i32, Vec<u8>);
    type ToolTipTuple = (String, Vec<PixmapEntry>, String, String);
    type MenuItemNode = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);

    #[derive(Clone)]
    struct SharedTrayState {
        inner: Arc<Mutex<TrayInner>>,
    }

    struct TrayInner {
        state: TrayStateUpdate,
        revision: u32,
        icon_theme_path: String,
        pixmaps: Vec<PixmapEntry>,
    }

    impl SharedTrayState {
        fn new(initial: TrayStateUpdate) -> Self {
            let icon_theme_path = desktop::icon_theme_dir().to_string_lossy().into_owned();
            let pixmaps = vec![
                (22, 22, render_tray_icon_argb32(22)),
                (32, 32, render_tray_icon_argb32(32)),
            ];
            Self {
                inner: Arc::new(Mutex::new(TrayInner {
                    state: initial,
                    revision: 1,
                    icon_theme_path,
                    pixmaps,
                })),
            }
        }

        fn apply_update(&self, next: TrayStateUpdate) -> Option<u32> {
            let mut guard = self.inner.lock().ok()?;
            if guard.state == next {
                return None;
            }
            guard.state = next;
            guard.revision = guard.revision.wrapping_add(1).max(1);
            Some(guard.revision)
        }

        fn snapshot(&self) -> (TrayStateUpdate, u32) {
            let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            (guard.state.clone(), guard.revision)
        }
    }

    fn truncate_label(s: &str, max_chars: usize) -> String {
        let mut out = String::new();
        for (idx, ch) in s.chars().enumerate() {
            if idx + 1 >= max_chars {
                out.push('…');
                break;
            }
            out.push(ch);
        }
        out
    }

    fn owned_str(s: &str) -> OwnedValue {
        OwnedValue::try_from(Value::from(s.to_string())).expect("string OwnedValue")
    }

    fn owned_bool(b: bool) -> OwnedValue {
        OwnedValue::from(b)
    }

    fn item_props(id: i32, st: &TrayStateUpdate) -> HashMap<String, OwnedValue> {
        let mut props = HashMap::new();
        match id {
            0 => {
                props.insert("children-display".to_string(), owned_str("submenu"));
            }
            ID_NOW_PLAYING => {
                let label = if st.has_track {
                    let prefix = if st.is_playing { "▶ " } else { "⏸ " };
                    let summary = if st.artist.is_empty() {
                        st.title.clone()
                    } else {
                        format!("{} — {}", st.title, st.artist)
                    };
                    format!("{prefix}{}", truncate_label(&summary, 42))
                } else {
                    "Sonydy · Prêt à écouter".to_string()
                };
                props.insert("label".to_string(), owned_str(&label));
                props.insert("enabled".to_string(), owned_bool(false));
                props.insert("visible".to_string(), owned_bool(true));
            }
            ID_SEP_1 | ID_SEP_2 | ID_SEP_3 => {
                props.insert("type".to_string(), owned_str("separator"));
                props.insert("visible".to_string(), owned_bool(true));
            }
            ID_TOGGLE_WIN => {
                let (label, icon) = if st.window_visible {
                    ("Masquer en arrière-plan", "window-minimize-symbolic")
                } else {
                    ("Ouvrir Sonydy", "window-restore-symbolic")
                };
                props.insert("label".to_string(), owned_str(label));
                props.insert("icon-name".to_string(), owned_str(icon));
                props.insert("enabled".to_string(), owned_bool(true));
                props.insert("visible".to_string(), owned_bool(true));
            }
            ID_PLAY_PAUSE => {
                let (label, icon) = if st.is_playing {
                    ("Pause", "media-playback-pause-symbolic")
                } else {
                    ("Lecture", "media-playback-start-symbolic")
                };
                props.insert("label".to_string(), owned_str(label));
                props.insert("icon-name".to_string(), owned_str(icon));
                props.insert("enabled".to_string(), owned_bool(true));
                props.insert("visible".to_string(), owned_bool(true));
            }
            ID_NEXT => {
                props.insert("label".to_string(), owned_str("Morceau suivant"));
                props.insert(
                    "icon-name".to_string(),
                    owned_str("media-skip-forward-symbolic"),
                );
                props.insert("enabled".to_string(), owned_bool(st.has_track));
                props.insert("visible".to_string(), owned_bool(true));
            }
            ID_PREV => {
                props.insert("label".to_string(), owned_str("Morceau précédent"));
                props.insert(
                    "icon-name".to_string(),
                    owned_str("media-skip-backward-symbolic"),
                );
                props.insert("enabled".to_string(), owned_bool(st.has_track));
                props.insert("visible".to_string(), owned_bool(true));
            }
            ID_FAVORITE => {
                let (label, icon) = if st.is_favorite {
                    ("Retirer des favoris", "starred-symbolic")
                } else {
                    ("Ajouter aux favoris", "non-starred-symbolic")
                };
                props.insert("label".to_string(), owned_str(label));
                props.insert("icon-name".to_string(), owned_str(icon));
                props.insert("enabled".to_string(), owned_bool(st.has_track));
                props.insert("visible".to_string(), owned_bool(true));
            }
            ID_QUIT => {
                props.insert("label".to_string(), owned_str("Quitter Sonydy"));
                props.insert(
                    "icon-name".to_string(),
                    owned_str("application-exit-symbolic"),
                );
                props.insert("enabled".to_string(), owned_bool(true));
                props.insert("visible".to_string(), owned_bool(true));
            }
            _ => {}
        }
        props
    }

    fn filter_props(
        mut props: HashMap<String, OwnedValue>,
        requested: &[String],
    ) -> HashMap<String, OwnedValue> {
        if !requested.is_empty() {
            props.retain(|k, _| requested.iter().any(|r| r == k));
        }
        props
    }

    const ALL_CHILD_IDS: [i32; 10] = [
        ID_NOW_PLAYING,
        ID_SEP_1,
        ID_TOGGLE_WIN,
        ID_SEP_2,
        ID_PLAY_PAUSE,
        ID_NEXT,
        ID_PREV,
        ID_FAVORITE,
        ID_SEP_3,
        ID_QUIT,
    ];

    struct StatusNotifierItem {
        shared: SharedTrayState,
        cmd_tx: Sender<TrayCommand>,
    }

    #[interface(name = "org.kde.StatusNotifierItem")]
    impl StatusNotifierItem {
        #[zbus(property)]
        fn category(&self) -> &'static str {
            "ApplicationStatus"
        }

        #[zbus(property)]
        fn id(&self) -> &'static str {
            "sonydy"
        }

        #[zbus(property)]
        fn title(&self) -> String {
            let (st, _) = self.shared.snapshot();
            if st.has_track && !st.title.is_empty() {
                format!("Sonydy — {}", truncate_label(&st.title, 36))
            } else {
                "Sonydy".to_string()
            }
        }

        #[zbus(property)]
        fn status(&self) -> &'static str {
            "Active"
        }

        #[zbus(property)]
        fn window_id(&self) -> u32 {
            0
        }

        #[zbus(property)]
        fn icon_name(&self) -> &'static str {
            desktop::APP_ID
        }

        #[zbus(property)]
        fn icon_theme_path(&self) -> String {
            self.shared
                .inner
                .lock()
                .map(|g| g.icon_theme_path.clone())
                .unwrap_or_default()
        }

        #[zbus(property)]
        fn icon_pixmap(&self) -> Vec<PixmapEntry> {
            self.shared
                .inner
                .lock()
                .map(|g| g.pixmaps.clone())
                .unwrap_or_default()
        }

        #[zbus(property)]
        fn overlay_icon_name(&self) -> &'static str {
            ""
        }

        #[zbus(property)]
        fn overlay_icon_pixmap(&self) -> Vec<PixmapEntry> {
            Vec::new()
        }

        #[zbus(property)]
        fn attention_icon_name(&self) -> &'static str {
            ""
        }

        #[zbus(property)]
        fn attention_icon_pixmap(&self) -> Vec<PixmapEntry> {
            Vec::new()
        }

        #[zbus(property)]
        fn attention_movie_name(&self) -> &'static str {
            ""
        }

        #[zbus(property)]
        fn tool_tip(&self) -> ToolTipTuple {
            let (st, _) = self.shared.snapshot();
            let sub = if st.has_track {
                let prefix = if st.is_playing {
                    "En lecture"
                } else {
                    "En pause"
                };
                if st.artist.is_empty() {
                    format!("{prefix} · {}", st.title)
                } else {
                    format!("{prefix} · {} — {}", st.title, st.artist)
                }
            } else {
                "Lecteur audio natif".to_string()
            };
            (
                desktop::APP_ID.to_string(),
                Vec::new(),
                "Sonydy".to_string(),
                sub,
            )
        }

        #[zbus(property)]
        fn item_is_menu(&self) -> bool {
            false
        }

        #[zbus(property)]
        fn menu(&self) -> OwnedObjectPath {
            OwnedObjectPath::try_from(MENU_PATH).expect("valid menu path")
        }

        fn activate(&self, _x: i32, _y: i32) {
            let _ = self.cmd_tx.send(TrayCommand::ToggleWindow);
        }

        fn secondary_activate(&self, _x: i32, _y: i32) {
            let _ = self.cmd_tx.send(TrayCommand::PlayPause);
        }

        fn context_menu(&self, _x: i32, _y: i32) {}

        fn scroll(&self, delta: i32, _orientation: &str) {
            if delta != 0 {
                let _ = self.cmd_tx.send(TrayCommand::VolumeDelta(delta));
            }
        }

        #[zbus(signal)]
        async fn new_title(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

        #[zbus(signal)]
        async fn new_icon(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

        #[zbus(signal)]
        async fn new_tool_tip(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

        #[zbus(signal)]
        async fn new_status(emitter: &SignalEmitter<'_>, status: &str) -> zbus::Result<()>;
    }

    struct DbusMenu {
        shared: SharedTrayState,
        cmd_tx: Sender<TrayCommand>,
    }

    impl DbusMenu {
        fn dispatch_click(&self, id: i32) {
            let (st, _) = self.shared.snapshot();
            let cmd = match id {
                ID_TOGGLE_WIN => {
                    if st.window_visible {
                        Some(TrayCommand::HideWindow)
                    } else {
                        Some(TrayCommand::ShowWindow)
                    }
                }
                ID_PLAY_PAUSE => Some(TrayCommand::PlayPause),
                ID_NEXT => Some(TrayCommand::Next),
                ID_PREV => Some(TrayCommand::Previous),
                ID_FAVORITE => Some(TrayCommand::ToggleFavorite),
                ID_QUIT => Some(TrayCommand::Quit),
                _ => None,
            };
            if let Some(c) = cmd {
                let _ = self.cmd_tx.send(c);
            }
        }
    }

    #[interface(name = "com.canonical.dbusmenu")]
    impl DbusMenu {
        #[zbus(property)]
        fn version(&self) -> u32 {
            3
        }

        #[zbus(property)]
        fn text_direction(&self) -> &'static str {
            "ltr"
        }

        #[zbus(property)]
        fn status(&self) -> &'static str {
            "normal"
        }

        #[zbus(property)]
        fn icon_theme_path(&self) -> Vec<String> {
            Vec::new()
        }

        fn get_layout(
            &self,
            parent_id: i32,
            recursion_depth: i32,
            property_names: Vec<String>,
        ) -> (u32, MenuItemNode) {
            let (st, rev) = self.shared.snapshot();
            let props = filter_props(item_props(parent_id, &st), &property_names);
            let mut children = Vec::new();
            if parent_id == 0 && recursion_depth != 0 {
                for child_id in ALL_CHILD_IDS {
                    let cprops = filter_props(item_props(child_id, &st), &property_names);
                    let child_node: MenuItemNode = (child_id, cprops, Vec::new());
                    if let Ok(val) = OwnedValue::try_from(Value::from(child_node)) {
                        children.push(val);
                    }
                }
            }
            (rev, (parent_id, props, children))
        }

        fn get_group_properties(
            &self,
            ids: Vec<i32>,
            property_names: Vec<String>,
        ) -> Vec<(i32, HashMap<String, OwnedValue>)> {
            let (st, _) = self.shared.snapshot();
            ids.into_iter()
                .map(|id| (id, filter_props(item_props(id, &st), &property_names)))
                .collect()
        }

        fn get_property(&self, id: i32, name: String) -> OwnedValue {
            let (st, _) = self.shared.snapshot();
            item_props(id, &st)
                .remove(&name)
                .unwrap_or_else(|| owned_str(""))
        }

        fn event(&self, id: i32, event_id: String, _data: OwnedValue, _timestamp: u32) {
            if event_id == "clicked" {
                self.dispatch_click(id);
            }
        }

        fn event_group(&self, events: Vec<(i32, String, OwnedValue, u32)>) -> Vec<i32> {
            for (id, event_id, _, _) in events {
                if event_id == "clicked" {
                    self.dispatch_click(id);
                }
            }
            Vec::new()
        }

        fn about_to_show(&self, _id: i32) -> bool {
            false
        }

        fn about_to_show_group(&self, _ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
            (Vec::new(), Vec::new())
        }

        #[zbus(signal)]
        async fn layout_updated(
            emitter: &SignalEmitter<'_>,
            revision: u32,
            parent: i32,
        ) -> zbus::Result<()>;
    }

    struct SingleInstanceService {
        cmd_tx: Sender<TrayCommand>,
    }

    #[interface(name = "io.github.LambertMondo.Sonydy")]
    impl SingleInstanceService {
        fn raise(&self) {
            let _ = self.cmd_tx.send(TrayCommand::ShowWindow);
        }
    }

    async fn register_with_watcher(conn: &zbus::Connection) {
        if let Ok(proxy) = zbus::Proxy::new(
            conn,
            "org.kde.StatusNotifierWatcher",
            "/StatusNotifierWatcher",
            "org.kde.StatusNotifierWatcher",
        )
        .await
        {
            if let Err(err) = proxy
                .call_method("RegisterStatusNotifierItem", &(ITEM_PATH,))
                .await
            {
                log::warn!("Enregistrement StatusNotifierItem impossible : {err}");
            }
        }
    }

    pub async fn run_tray_loop(
        initial: TrayStateUpdate,
        cmd_tx: Sender<TrayCommand>,
        control_rx: Receiver<TrayControl>,
    ) {
        let shared = SharedTrayState::new(initial);
        let item = StatusNotifierItem {
            shared: shared.clone(),
            cmd_tx: cmd_tx.clone(),
        };
        let menu = DbusMenu {
            shared: shared.clone(),
            cmd_tx: cmd_tx.clone(),
        };
        let instance = SingleInstanceService { cmd_tx };

        let conn = match zbus::connection::Builder::session()
            .and_then(|b| b.serve_at(ITEM_PATH, item))
            .and_then(|b| b.serve_at(MENU_PATH, menu))
            .and_then(|b| b.serve_at(INSTANCE_PATH, instance))
        {
            Ok(builder) => match builder.build().await {
                Ok(c) => c,
                Err(err) => {
                    log::warn!("Barre système D-Bus indisponible (non bloquant) : {err}");
                    return;
                }
            },
            Err(err) => {
                log::warn!("Initialisation D-Bus barre système échouée : {err}");
                return;
            }
        };

        // Enregistre le nom mono-instance (best-effort) et s'enregistre auprès de StatusNotifierWatcher
        let _ = conn.request_name(desktop::APP_ID).await;
        register_with_watcher(&conn).await;

        let item_emitter = SignalEmitter::new(&conn, ITEM_PATH).ok();
        let menu_emitter = SignalEmitter::new(&conn, MENU_PATH).ok();

        loop {
            let mut latest: Option<TrayStateUpdate> = None;
            let mut shutdown = false;

            while let Ok(msg) = control_rx.try_recv() {
                match msg {
                    TrayControl::Update(u) => latest = Some(u),
                    TrayControl::Shutdown => {
                        shutdown = true;
                        break;
                    }
                }
            }
            if shutdown {
                break;
            }

            if let Some(update) = latest {
                if let Some(new_rev) = shared.apply_update(update) {
                    if let Some(emitter) = &item_emitter {
                        let _ = StatusNotifierItem::new_title(emitter).await;
                        let _ = StatusNotifierItem::new_tool_tip(emitter).await;
                    }
                    if let Some(emitter) = &menu_emitter {
                        let _ = DbusMenu::layout_updated(emitter, new_rev, 0).await;
                    }
                }
            }

            smol::Timer::after(Duration::from_millis(120)).await;
        }
    }
}

#[cfg(target_os = "linux")]
use linux_sni::run_tray_loop;
