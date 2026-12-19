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

fn main() -> anyhow::Result<()> {
    if std::env::args_os().len() == 2
        && std::env::args_os().nth(1).is_some_and(|arg| arg == "--version" || arg == "-V")
    {
        println!("sonydy {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    // glibc allocator tuning + light iGPU selection BEFORE any thread or Vulkan init
    perf::configure_process_before_threads();

    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("sonydy=info"))
        .init();

    let mut args = std::env::args_os().skip(1).peekable();
    if args.len() == 1
        && let Some(flag) = args.peek()
        && (flag == "--install-desktop" || flag == "--default-audio")
    {
        desktop::install_desktop_integration(&std::env::current_exe()?)?;
        if flag == "--default-audio" {
            desktop::set_default_audio()?;
        }
        return Ok(());
    }
    if args.peek().is_some_and(|arg| arg == "--") {
        args.next();
    }
    // Resolve relative paths in the caller's directory before forwarding them.
    let files = args.map(|arg| {
        if let Some(uri) = arg.to_str().filter(|s| s.starts_with("file:")) {
            desktop::local_uri(uri).ok_or_else(|| anyhow::anyhow!("Invalid local URI: {uri}"))
        } else {
            Ok(std::path::absolute(arg)?)
        }
    }).collect::<anyhow::Result<Vec<_>>>()?;

    #[cfg(target_os = "linux")]
    let activation =
        match dirs::runtime_dir().map(|dir| integrations::activation::Activation::bind(&dir, &files)) {
            Some(Ok(None)) => return Ok(()),
            Some(Ok(owner)) => owner,
            Some(Err(err)) => {
                log::warn!("Local activation unavailable: {err}");
                None
            }
            None => None,
        };

    if try_activate_existing_instance(&files) {
        return Ok(());
    }
    if let Err(err) = desktop::install_desktop_integration(&desktop::resolve_preferred_exe()) {
        log::warn!("Desktop integration unavailable: {err}");
    }

    let mut session = SonydySession::boot(
        #[cfg(target_os = "linux")]
        activation,
    );
    session.open_files(files);
    Application::new().with_assets(SonydyAssets).run(move |cx| {
        SonydyAssets::register_fonts(cx);
        show_window(session, cx);
    });
    Ok(())
}

// One GPUI loop for the whole lifetime of the player.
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
        // Transparent only for the CSD rounded-corner shadow margin;
        // the app frame itself is fully opaque with a blurred background.
        window_background: WindowBackgroundAppearance::Transparent,
        window_decorations: Some(WindowDecorations::Client),
        app_id: Some(desktop::APP_ID.to_string()),
        ..Default::default()
    };

    cx.open_window(options, |window, cx| {
        cx.new(|cx| SonydyApp::from_session(session, window, cx))
    })
    .expect("Cannot open the Sonydy window");
    cx.activate(true);
}
