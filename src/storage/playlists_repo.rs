use crate::models::Playlist;
use crate::storage::Database;
use anyhow::Result;
use rusqlite::params;
use std::time::{SystemTime, UNIX_EPOCH};

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl Database {
    pub fn list_playlists(&self) -> Result<Vec<Playlist>> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, name, description, created_at FROM playlists ORDER BY created_at ASC, id ASC",
        )?;
        let mut playlists: Vec<Playlist> = stmt
            .query_map([], |r| {
                Ok(Playlist {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    description: r.get(2)?,
                    created_at: r.get(3)?,
                    track_ids: Vec::new(),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(stmt);

        let mut track_stmt = conn.prepare(
            "SELECT track_id FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position ASC",
        )?;
        for pl in &mut playlists {
            let ids = track_stmt
                .query_map(params![pl.id], |r| r.get::<_, i64>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            pl.track_ids = ids;
        }
        Ok(playlists)
    }

    pub fn create_playlist(&self, name: &str, description: &str) -> Result<Playlist> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let ts = now_unix();
        conn.execute(
            "INSERT INTO playlists (name, description, created_at) VALUES (?1, ?2, ?3)",
            params![name.trim(), description.trim(), ts],
        )?;
        let id = conn.last_insert_rowid();
        Ok(Playlist {
            id,
            name: name.trim().to_string(),
            description: description.trim().to_string(),
            created_at: ts,
            track_ids: Vec::new(),
        })
    }

    pub fn update_playlist(&self, playlist_id: i64, name: &str, description: &str) -> Result<()> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        conn.execute(
            "UPDATE playlists SET name = ?1, description = ?2 WHERE id = ?3",
            params![name.trim(), description.trim(), playlist_id],
        )?;
        Ok(())
    }

    pub fn delete_playlist(&self, playlist_id: i64) -> Result<()> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        conn.execute("DELETE FROM playlists WHERE id = ?1", params![playlist_id])?;
        Ok(())
    }

    pub fn add_track_to_playlist(&self, playlist_id: i64, track_id: i64) -> Result<bool> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let next_pos: i64 = conn.query_row(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM playlist_tracks WHERE playlist_id = ?1",
            params![playlist_id],
            |r| r.get(0),
        )?;
        let inserted = conn.execute(
            "INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_id, position) VALUES (?1, ?2, ?3)",
            params![playlist_id, track_id, next_pos],
        )?;
        Ok(inserted > 0)
    }

    pub fn remove_track_from_playlist(&self, playlist_id: i64, track_id: i64) -> Result<()> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        conn.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1 AND track_id = ?2",
            params![playlist_id, track_id],
        )?;
        Ok(())
    }
}
