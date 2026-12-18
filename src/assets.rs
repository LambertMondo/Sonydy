use anyhow::Result;
use gpui::{App, AssetSource, SharedString};
use std::borrow::Cow;

pub struct SonydyAssets;

pub const BRAND_FONT_FAMILY: &str = "Plus Jakarta Sans";

const EMBEDDED_FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/PlusJakartaSans-Regular.ttf"),
    include_bytes!("../assets/fonts/PlusJakartaSans-Medium.ttf"),
    include_bytes!("../assets/fonts/PlusJakartaSans-SemiBold.ttf"),
    include_bytes!("../assets/fonts/PlusJakartaSans-Bold.ttf"),
    include_bytes!("../assets/fonts/PlusJakartaSans-ExtraBold.ttf"),
];

impl SonydyAssets {
    /// Registers the bundled Plus Jakarta Sans font (5 weights).
    pub fn register_fonts(cx: &App) {
        let fonts = EMBEDDED_FONTS
            .iter()
            .map(|bytes| Cow::Borrowed(*bytes))
            .collect();
        if let Err(err) = cx.text_system().add_fonts(fonts) {
            log::warn!("Cannot load Plus Jakarta Sans: {err}");
        }
    }
}

const ICONS: &[(&str, &[u8])] = &[
    (
        "brand/sonydy-complet.svg",
        include_bytes!("../assets/brand/sonydy-complet.svg"),
    ),
    (
        "brand/sonydy-oiseau.svg",
        include_bytes!("../assets/brand/sonydy-oiseau.svg"),
    ),
    ("icons/chart.svg", include_bytes!("../assets/icons/chart.svg")),
    ("icons/github.svg", include_bytes!("../assets/icons/github.svg")),
    (
        "icons/linkedin.svg",
        include_bytes!("../assets/icons/linkedin.svg"),
    ),
    ("icons/albums.svg", include_bytes!("../assets/icons/albums.svg")),
    ("icons/heart.svg", include_bytes!("../assets/icons/heart.svg")),
    (
        "icons/heart-filled.svg",
        include_bytes!("../assets/icons/heart-filled.svg"),
    ),
    (
        "icons/playlist.svg",
        include_bytes!("../assets/icons/playlist.svg"),
    ),
    ("icons/list.svg", include_bytes!("../assets/icons/list.svg")),
    (
        "icons/settings.svg",
        include_bytes!("../assets/icons/settings.svg"),
    ),
    (
        "icons/search.svg",
        include_bytes!("../assets/icons/search.svg"),
    ),
    ("icons/play.svg", include_bytes!("../assets/icons/play.svg")),
    ("icons/pause.svg", include_bytes!("../assets/icons/pause.svg")),
    ("icons/prev.svg", include_bytes!("../assets/icons/prev.svg")),
    ("icons/next.svg", include_bytes!("../assets/icons/next.svg")),
    (
        "icons/shuffle.svg",
        include_bytes!("../assets/icons/shuffle.svg"),
    ),
    (
        "icons/repeat.svg",
        include_bytes!("../assets/icons/repeat.svg"),
    ),
    (
        "icons/repeat-one.svg",
        include_bytes!("../assets/icons/repeat-one.svg"),
    ),
    (
        "icons/volume.svg",
        include_bytes!("../assets/icons/volume.svg"),
    ),
    (
        "icons/volume-mute.svg",
        include_bytes!("../assets/icons/volume-mute.svg"),
    ),
    (
        "icons/expand.svg",
        include_bytes!("../assets/icons/expand.svg"),
    ),
    (
        "icons/chevron-down.svg",
        include_bytes!("../assets/icons/chevron-down.svg"),
    ),
    (
        "icons/chevron-up.svg",
        include_bytes!("../assets/icons/chevron-up.svg"),
    ),
    (
        "icons/chevron-left.svg",
        include_bytes!("../assets/icons/chevron-left.svg"),
    ),
    ("icons/plus.svg", include_bytes!("../assets/icons/plus.svg")),
    ("icons/trash.svg", include_bytes!("../assets/icons/trash.svg")),
    (
        "icons/folder.svg",
        include_bytes!("../assets/icons/folder.svg"),
    ),
    (
        "icons/headphones.svg",
        include_bytes!("../assets/icons/headphones.svg"),
    ),
    (
        "icons/refresh.svg",
        include_bytes!("../assets/icons/refresh.svg"),
    ),
    ("icons/close.svg", include_bytes!("../assets/icons/close.svg")),
    (
        "icons/music-note.svg",
        include_bytes!("../assets/icons/music-note.svg"),
    ),
    ("icons/minus.svg", include_bytes!("../assets/icons/minus.svg")),
    (
        "icons/maximize.svg",
        include_bytes!("../assets/icons/maximize.svg"),
    ),
    (
        "icons/compact.svg",
        include_bytes!("../assets/icons/compact.svg"),
    ),
    (
        "icons/panel-left.svg",
        include_bytes!("../assets/icons/panel-left.svg"),
    ),
    ("icons/check.svg", include_bytes!("../assets/icons/check.svg")),
    ("icons/star.svg", include_bytes!("../assets/icons/star.svg")),
    ("icons/help.svg", include_bytes!("../assets/icons/help.svg")),
    ("icons/edit.svg", include_bytes!("../assets/icons/edit.svg")),
    ("icons/lyrics.svg", include_bytes!("../assets/icons/lyrics.svg")),
    ("icons/queue.svg", include_bytes!("../assets/icons/queue.svg")),
    (
        "icons/recenter.svg",
        include_bytes!("../assets/icons/recenter.svg"),
    ),
];

impl AssetSource for SonydyAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS
            .iter()
            .find(|(k, _)| *k == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(ICONS
            .iter()
            .filter(|(k, _)| k.starts_with(path))
            .map(|(k, _)| SharedString::from(*k))
            .collect())
    }
}
