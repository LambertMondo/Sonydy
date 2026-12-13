pub mod db;
pub mod playlists_repo;
pub mod settings_repo;
pub mod tracks_repo;

pub use db::Database;
pub use settings_repo::{load_settings, save_settings};

use std::path::PathBuf;

pub fn config_dir() -> PathBuf {
    let dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("sonydy");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn data_dir() -> PathBuf {
    let dir = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("sonydy");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn artwork_cache_dir() -> PathBuf {
    let dir = dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("sonydy")
        .join("artwork");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn db_path() -> PathBuf {
    data_dir().join("library.db")
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}
