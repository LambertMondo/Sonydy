//! Sonydy's window icon in the taskbar, dock and app launcher.
//!
//! On Wayland, the compositor matches a window to the `.desktop` file named after its
//! `app_id` (or `StartupWMClass`), so Sonydy atomically installs its SVG logo and
//! `.desktop` entry in `~/.local/share` at launch.

use std::path::{Path, PathBuf};

/// Wayland `app_id` and `StartupWMClass`.
pub const APP_ID: &str = "io.github.LambertMondo.Sonydy";

/// Night-blue square of `assets/brand`, for the dock, the launcher and the window switcher.
pub const ICON_SVG: &str = include_str!("../../assets/brand/sonydy-bleu-nuit.svg");

/// The bird alone, black: a monochrome mask for the system bar.
pub const BIRD_SVG: &str = include_str!("../../assets/brand/sonydy-oiseau.svg");

/// Icon name of the cream bird installed next to the app icon for the system bar.
pub const TRAY_ICON: &str = "io.github.LambertMondo.Sonydy-tray";

/// Folder of the `io.github.LambertMondo.Sonydy.svg` app icon and of the tray bird.
pub fn icon_theme_dir() -> PathBuf {
    data_home().join("icons/hicolor/scalable/apps")
}

/// Installs or updates the icon and `.desktop` file in `~/.local/share`.
/// No-op when up to date; silent on permission errors.
pub fn install_desktop_integration() {
    let exe = resolve_preferred_exe();
    let Some(exe_str) = exe.to_str() else {
        return;
    };
    let data = data_home();
    let icon = icon_theme_dir().join(format!("{APP_ID}.svg"));
    let entry = data.join("applications").join(format!("{APP_ID}.desktop"));
    let Some(icon_str) = icon.to_str() else {
        return;
    };

    if write_if_changed(&icon, ICON_SVG).is_ok() {
        let _ = write_if_changed(&entry, &desktop_entry(exe_str, icon_str));
    }
    // Cream, the brand color on dark backgrounds such as most system bars.
    let tray = BIRD_SVG.replacen("<path ", "<path fill=\"#FFF7E7\" ", 1);
    let _ = write_if_changed(&icon_theme_dir().join(format!("{TRAY_ICON}.svg")), &tray);
}

fn resolve_preferred_exe() -> PathBuf {
    let local_bin = dirs::home_dir()
        .map(|h| h.join(".local/bin/sonydy"))
        .filter(|p| p.exists());
    local_bin
        .or_else(|| std::env::current_exe().ok())
        .unwrap_or_else(|| PathBuf::from("sonydy"))
}

fn data_home() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            dirs::home_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join(".local/share")
        })
}

pub fn desktop_entry(exe: &str, icon_path: &str) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Sonydy\n\
         GenericName=Music Player\n\
         GenericName[fr]=Lecteur de musique\n\
         Comment=Native glassy music player built with Rust and GPUI\n\
         Comment[fr]=Lecteur de musique natif glassy en Rust et GPUI\n\
         Exec={} %F\n\
         Icon={}\n\
         Terminal=false\n\
         Categories=AudioVideo;Audio;Player;Music;\n\
         Keywords=music;audio;player;flac;mp3;opus;sonydy;\n\
         Keywords[fr]=musique;audio;lecteur;flac;mp3;opus;sonydy;\n\
         StartupNotify=true\n\
         StartupWMClass={APP_ID}\n",
        exec_arg(exe),
        icon_path.replace('\\', "\\\\"),
    )
}

fn exec_arg(path: &str) -> String {
    let path = path.replace('%', "%%");
    let arg = if path
        .chars()
        .any(|c| " \t\n\"'\\><~|&;$*?#()`".contains(c))
    {
        let mut quoted = String::from("\"");
        for c in path.chars() {
            if matches!(c, '"' | '`' | '$' | '\\') {
                quoted.push('\\');
            }
            quoted.push(c);
        }
        quoted.push('"');
        quoted
    } else {
        path
    };
    arg.replace('\\', "\\\\")
}

fn write_if_changed(path: &Path, content: &str) -> std::io::Result<()> {
    if std::fs::read_to_string(path).is_ok_and(|old| old == content) {
        return Ok(());
    }
    let dir = path.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    std::fs::create_dir_all(dir)?;
    let name = path
        .file_name()
        .ok_or(std::io::ErrorKind::InvalidInput)?
        .to_string_lossy();
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    std::fs::write(&tmp, content)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}
