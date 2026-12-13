mod app;
mod assets;
mod audio;
mod integrations;
mod library;
mod models;
mod storage;
mod theme;
mod ui;
#[cfg(test)]
mod tests;

use crate::app::SonydyApp;
use crate::assets::SonydyAssets;
use crate::storage::load_settings;
use gpui::{
    px, size, App, AppContext, Application, Bounds, TitlebarOptions, WindowBackgroundAppearance,
    WindowBounds, WindowOptions,
};

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("sonydy=info"))
        .init();

    let initial_settings = load_settings();
    let initial_bg = if initial_settings.window_transparency {
        WindowBackgroundAppearance::Blurred
    } else {
        WindowBackgroundAppearance::Opaque
    };

    Application::new()
        .with_assets(SonydyAssets)
        .run(move |cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(1280.0), px(820.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(860.0), px(580.0))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Sonydy".into()),
                    ..Default::default()
                }),
                window_background: initial_bg,
                app_id: Some("sonydy".to_string()),
                ..Default::default()
            };

            cx.open_window(options, |window, cx| {
                cx.new(|cx| SonydyApp::new(window, cx))
            })
            .expect("Impossible d'ouvrir la fenêtre Sonydy");

            cx.activate(true);
        });
}
