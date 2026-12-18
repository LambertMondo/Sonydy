//! Sonydy's window icon in the taskbar, dock and app launcher.
//!
//! On Wayland, the compositor matches a window to the `.desktop` file named after its
//! `app_id` (or `StartupWMClass`), so Sonydy atomically installs its SVG logo and
//! `.desktop` entry in `~/.local/share` at launch.

use std::path::{Path, PathBuf};

/// Wayland `app_id` and `StartupWMClass`.
pub const APP_ID: &str = "io.github.LambertMondo.Sonydy";

// Linux shared-mime-info names, including common aliases on older desktops.
// Never claim video containers, playlists or the generic application/ogg type.
pub const AUDIO_MIME_TYPES: &[&str] = &[
    "audio/mpeg",
    "audio/mp2",
    "audio/flac",
    "audio/x-flac",
    "audio/vnd.wave",
    "audio/x-wav",
    "audio/wav",
    "audio/x-aiff",
    "audio/x-aifc",
    "audio/ogg",
    "audio/x-vorbis+ogg",
    "audio/x-flac+ogg",
    "audio/x-opus+ogg",
    "audio/opus",
    "audio/x-speex+ogg",
    "audio/x-speex",
    "audio/mp4",
    "audio/x-m4a",
    "audio/x-m4b",
    "audio/aac",
    "audio/x-aac",
    "audio/x-caf",
    "audio/x-matroska",
    "audio/webm",
    "audio/x-ms-wma",
    "audio/x-ape",
    "audio/x-wavpack",
    "audio/x-musepack",
    "audio/x-dsf",
    "audio/x-dff",
    "audio/ac3",
    "audio/AMR",
    "audio/basic",
];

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

/// The installer and the self-registering binary use exactly the same launcher.
pub fn install_desktop_integration(exe: &Path) -> std::io::Result<()> {
    let icon = icon_theme_dir().join(format!("{APP_ID}.svg"));
    let applications = data_home().join("applications");
    let entry = applications.join(format!("{APP_ID}.desktop"));
    let (Some(exe), Some(icon_path)) = (exe.to_str(), icon.to_str()) else {
        return Err(std::io::ErrorKind::InvalidInput.into());
    };
    write_if_changed(&icon, ICON_SVG)?;
    let tray = BIRD_SVG.replacen("<path ", "<path fill=\"#FFF7E7\" ", 1);
    write_if_changed(&icon_theme_dir().join(format!("{TRAY_ICON}.svg")), &tray)?;
    if write_if_changed(&entry, &desktop_entry(exe, icon_path))? {
        let _ = std::process::Command::new("update-desktop-database")
            .arg(&applications)
            .status();
    }
    Ok(())
}

pub fn set_default_audio() -> anyhow::Result<()> {
    let status = std::process::Command::new("xdg-mime")
        .args(["default", &format!("{APP_ID}.desktop")])
        .args(AUDIO_MIME_TYPES)
        .status()?;
    anyhow::ensure!(status.success(), "xdg-mime failed: {status}");
    Ok(())
}

pub fn resolve_preferred_exe() -> PathBuf {
    let local_bin = dirs::home_dir()
        .map(|h| h.join(".local/bin/sonydy"))
        .filter(|p| p.exists());
    let current = std::env::current_exe().ok();
    // Preserve an explicit installation outside ~/.local/bin even if another
    // copy exists there. A development build should not take over the launcher.
    if let Some(path) = current.as_ref()
        && local_bin.as_ref() != Some(path)
        && let Some(exe) = path.to_str()
        && let Ok(entry) = std::fs::read_to_string(
            data_home().join(format!("applications/{APP_ID}.desktop")),
        )
    {
        let expected = format!("Exec={} %F", exec_arg(exe));
        if entry.lines().any(|line| line == expected) {
            return path.clone();
        }
    }
    local_bin
        .or(current)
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

pub fn local_uri(uri: &str) -> Option<PathBuf> {
    let url = url::Url::parse(uri).ok()?;
    if url.scheme() != "file" || url.host_str().is_some() {
        return None;
    }
    url.to_file_path().ok()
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
         MimeType={};\n\
         Categories=AudioVideo;Audio;Player;Music;\n\
         Keywords=music;audio;player;flac;mp3;opus;sonydy;\n\
         Keywords[fr]=musique;audio;lecteur;flac;mp3;opus;sonydy;\n\
         StartupNotify=true\n\
         StartupWMClass={APP_ID}\n",
        exec_arg(exe),
        icon_path.replace('\\', "\\\\"),
        AUDIO_MIME_TYPES.join(";"),
    )
}

fn exec_arg(path: &str) -> String {
    let path = path.replace('%', "%%");
    let arg = if path.chars().any(|c| " \t\n\"'\\><~|&;$*?#()`".contains(c)) {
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

fn write_if_changed(path: &Path, content: &str) -> std::io::Result<bool> {
    if std::fs::read_to_string(path).is_ok_and(|old| old == content) {
        return Ok(false);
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
    })?;
    Ok(true)
}
