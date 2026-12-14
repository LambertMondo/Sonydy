mod app;
mod assets;
mod audio;
mod integrations;
mod library;
mod models;
mod perf;
mod storage;
mod theme;
mod ui;
#[cfg(test)]
mod tests;

use crate::app::SonydyApp;
use crate::assets::SonydyAssets;
use crate::integrations::desktop;
use gpui::{
    px, size, App, AppContext, Application, Bounds, TitlebarOptions, WindowBackgroundAppearance,
    WindowBounds, WindowDecorations, WindowOptions,
};

fn main() {
    // Optimisation allocateur glibc + sélection iGPU légère AVANT tout thread / init Vulkan
    perf::configure_process_before_threads();

    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("sonydy=info"))
        .init();

    // Installe/met à jour le logo officiel et l'entrée .desktop (icône du processus Wayland/GNOME)
    desktop::install_desktop_integration();

    Application::new()
        .with_assets(SonydyAssets)
        .run(move |cx: &mut App| {
            SonydyAssets::register_fonts(cx);
            let bounds = Bounds::centered(None, size(px(1240.0), px(800.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(360.0), px(560.0))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Sonydy".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                // Transparent uniquement pour la marge d'ombre externe des coins arrondis CSD ;
                // le cadre interne de l'application est 100% opaque avec fond flouté.
                window_background: WindowBackgroundAppearance::Transparent,
                window_decorations: Some(WindowDecorations::Client),
                app_id: Some(desktop::APP_ID.to_string()),
                ..Default::default()
            };

            cx.open_window(options, |window, cx| {
                cx.new(|cx| SonydyApp::new(window, cx))
            })
            .expect("Impossible d'ouvrir la fenêtre Sonydy");

            cx.activate(true);
        });
}
