//! Icône de la fenêtre Sonydy dans la barre des tâches, le dock et le lanceur d'applications.
//!
//! Sous Wayland, le compositeur associe l'icône d'une fenêtre au fichier `.desktop` dont le nom
//! (ou `StartupWMClass`) correspond à l'`app_id`. Au lancement, Sonydy installe donc de manière
//! atomique son logo SVG officiel et son entrée `.desktop` dans `~/.local/share` (sur le même
//! modèle que Sidetty).

use std::path::{Path, PathBuf};

/// `app_id` Wayland et `StartupWMClass` de Sonydy.
pub const APP_ID: &str = "io.github.LambertMondo.Sonydy";

/// Logo vectoriel officiel de Sonydy embarqué dans le binaire.
pub const ICON_SVG: &str = include_str!("../../assets/sonydy.svg");

/// Dossier contenant le logo vectoriel officiel `io.github.LambertMondo.Sonydy.svg`.
pub fn icon_theme_dir() -> PathBuf {
    data_home().join("icons/hicolor/scalable/apps")
}

/// Installe ou met à jour l'icône et le fichier `.desktop` dans `~/.local/share`.
/// Ne réécrit rien si déjà à jour ; silencieux en cas d'erreur de permission.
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
