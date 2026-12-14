use anyhow::{Context, Result};
use rusqlite::Connection;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct Database {
    pub(crate) conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)
            .with_context(|| format!("Impossible d'ouvrir la base SQLite : {}", path.display()))?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.migrate()?;
        Ok(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<()> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;
            PRAGMA synchronous = NORMAL;
            PRAGMA cache_size = -512;
            PRAGMA temp_store = FILE;

            CREATE TABLE IF NOT EXISTS tracks (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                path            TEXT NOT NULL UNIQUE,
                title           TEXT NOT NULL,
                artist          TEXT NOT NULL,
                album           TEXT NOT NULL,
                album_artist    TEXT,
                track_number    INTEGER,
                disc_number     INTEGER,
                year            INTEGER,
                genre           TEXT,
                duration_secs   REAL NOT NULL DEFAULT 0.0,
                format          TEXT NOT NULL DEFAULT 'AUDIO',
                sample_rate     INTEGER,
                bit_depth       INTEGER,
                bitrate_kbps    INTEGER,
                play_count      INTEGER NOT NULL DEFAULT 0,
                last_played_at  INTEGER,
                is_favorite     INTEGER NOT NULL DEFAULT 0,
                artwork_path    TEXT,
                ambient_r       INTEGER,
                ambient_g       INTEGER,
                ambient_b       INTEGER,
                ambient2_r      INTEGER,
                ambient2_g      INTEGER,
                ambient2_b      INTEGER,
                file_mtime      INTEGER NOT NULL DEFAULT 0
            );

            CREATE INDEX IF NOT EXISTS idx_tracks_play_count ON tracks(play_count DESC);
            CREATE INDEX IF NOT EXISTS idx_tracks_favorite ON tracks(is_favorite);
            CREATE INDEX IF NOT EXISTS idx_tracks_album ON tracks(album);

            CREATE TABLE IF NOT EXISTS playlists (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                name        TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                created_at  INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS playlist_tracks (
                playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
                track_id    INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                position    INTEGER NOT NULL,
                PRIMARY KEY (playlist_id, track_id)
            );
            "#,
        )?;
        Ok(())
    }

    /// Libère le cache de pages SQLite inutilisé après un chargement ou un scan.
    pub fn shrink_memory(&self) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE); PRAGMA shrink_memory;");
        }
    }
}
