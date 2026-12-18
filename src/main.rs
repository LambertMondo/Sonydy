mod app;
mod assets;
mod audio;
mod integrations;
mod i18n;
mod library;
mod models;
mod perf;
mod storage;
#[cfg(test)]
mod tests;
mod theme;
mod ui;

use crate::app::{BackgroundExit, SonydyApp, SonydySession};
use crate::assets::SonydyAssets;
use crate::integrations::{desktop, try_activate_existing_instance};
use gpui::{
    App, AppContext, Application, Bounds, TitlebarOptions, WindowBackgroundAppearance,
    WindowBounds, WindowDecorations, WindowOptions, px, size,
};

fn main() {
    // Optimisation allocateur glibc + sélection iGPU légère AVANT tout thread / init Vulkan
    perf::configure_process_before_threads();

    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("sonydy=info"))
        .init();

    #[cfg(target_os = "linux")]
    let activation =
        match dirs::runtime_dir().map(|dir| integrations::activation::Activation::bind(&dir)) {
            Some(Ok(None)) => return,
            Some(Ok(owner)) => owner,
            Some(Err(err)) => {
                log::warn!("Activation locale indisponible : {err}");
                None
            }
            None => None,
        };

    // Si Sonydy tourne déjà (en arrière-plan ou au premier plan), réveille sa fenêtre et quitte
    if try_activate_existing_instance() {
        return;
    }

    // Installe/met à jour le logo officiel et l'entrée .desktop (icône du processus Wayland/GNOME)
    desktop::install_desktop_integration();

    let session = SonydySession::boot(
        #[cfg(target_os = "linux")]
        activation,
    );
    Application::new().with_assets(SonydyAssets).run(move |cx| {
        SonydyAssets::register_fonts(cx);
        show_window(session, cx);
    });
}

// Une seule boucle GPUI pour toute la durée de vie du lecteur.
fn play_in_background(mut session: SonydySession, cx: &mut App) {
    cx.spawn(async move |cx| {
        session.enter_background();
        loop {
            match session.background_tick() {
                Some(BackgroundExit::ShowWindow) => {
                    let _ = cx.update(|cx| show_window(session, cx));
                    break;
                }
                Some(BackgroundExit::Quit) => {
                    session.shutdown_audio();
                    let _ = cx.update(|cx| cx.quit());
                    break;
                }
                None => {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(100))
                        .await
                }
            }
        }
    })
    .detach();
}

fn show_window(session: SonydySession, cx: &mut App) {
    let (win_w, win_h) = session.saved_window_size;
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

    cx.open_window(options, |window, cx| {
        cx.new(|cx| SonydyApp::from_session(session, window, cx))
    })
    .expect("Impossible d'ouvrir la fenêtre Sonydy");
    cx.activate(true);
}
