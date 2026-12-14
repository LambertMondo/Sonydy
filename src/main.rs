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

use crate::app::{BackgroundExit, SonydyApp, SonydySession};
use crate::assets::SonydyAssets;
use crate::integrations::{desktop, try_activate_existing_instance};
use gpui::{
    px, size, App, AppContext, Application, Bounds, TitlebarOptions, WindowBackgroundAppearance,
    WindowBounds, WindowDecorations, WindowOptions,
};
use std::sync::{Arc, Mutex};

fn main() {
    // Optimisation allocateur glibc + sélection iGPU légère AVANT tout thread / init Vulkan
    perf::configure_process_before_threads();

    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("sonydy=info"))
        .init();

    // Si Sonydy tourne déjà (en arrière-plan ou au premier plan), réveille sa fenêtre et quitte
    if try_activate_existing_instance() {
        return;
    }

    // Installe/met à jour le logo officiel et l'entrée .desktop (icône du processus Wayland/GNOME)
    desktop::install_desktop_integration();

    let handoff: Arc<Mutex<Option<SonydySession>>> =
        Arc::new(Mutex::new(Some(SonydySession::boot())));

    loop {
        let Some(session) = handoff.lock().ok().and_then(|mut g| g.take()) else {
            break;
        };
        let (win_w, win_h) = session.saved_window_size;
        let session_cell = std::cell::RefCell::new(Some(session));
        let handoff_ui = handoff.clone();

        Application::new()
            .with_assets(SonydyAssets)
            .run(move |cx: &mut App| {
                SonydyAssets::register_fonts(cx);
                let bounds = Bounds::centered(None, size(px(win_w), px(win_h)), cx);
                let options = WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(380.0), px(620.0))),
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

                let taken = session_cell
                    .borrow_mut()
                    .take()
                    .expect("SonydySession disponible à l'ouverture de fenêtre");

                cx.open_window(options, |window, cx| {
                    cx.new(|cx| SonydyApp::from_session(taken, handoff_ui, window, cx))
                })
                .expect("Impossible d'ouvrir la fenêtre Sonydy");

                cx.activate(true);
            });

        // Restitue immédiatement le tas GPU/Wayland au système dès fermeture de fenêtre
        perf::reclaim_unused_heap();

        // Si l'utilisateur a choisi de maintenir en arrière-plan, la session est rendue dans `handoff`
        let Some(mut bg_session) = handoff.lock().ok().and_then(|mut g| g.take()) else {
            break;
        };

        match bg_session.run_background_until_wake() {
            BackgroundExit::ShowWindow => {
                if let Ok(mut guard) = handoff.lock() {
                    *guard = Some(bg_session);
                }
            }
            BackgroundExit::Quit => {
                bg_session.shutdown_audio();
                break;
            }
        }
    }
}
