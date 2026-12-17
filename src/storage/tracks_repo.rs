use crate::models::Track;
use crate::storage::Database;
use anyhow::Result;
use rusqlite::{params, OptionalExtension, Row};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn row_to_track(row: &Row<'_>) -> rusqlite::Result<Track> {
    let path_str: String = row.get(1)?;
    let artwork_str: Option<String> = row.get(18)?;
    let ambient_rgb = match (
        row.get::<_, Option<u8>>(19)?,
        row.get::<_, Option<u8>>(20)?,
        row.get::<_, Option<u8>>(21)?,
    ) {
        (Some(r), Some(g), Some(b)) => Some([r, g, b]),
        _ => None,
    };
    let ambient_secondary_rgb = match (
        row.get::<_, Option<u8>>(22)?,
        row.get::<_, Option<u8>>(23)?,
        row.get::<_, Option<u8>>(24)?,
    ) {
        (Some(r), Some(g), Some(b)) => Some([r, g, b]),
        _ => None,
    };

    Ok(Track {
        id: row.get(0)?,
        path: PathBuf::from(path_str),
        title: row.get(2)?,
        artist: row.get(3)?,
        album: row.get(4)?,
        album_artist: row.get(5)?,
        track_number: row.get(6)?,
        disc_number: row.get(7)?,
        year: row.get(8)?,
        genre: row.get(9)?,
        duration_secs: row.get(10)?,
        format: row.get(11)?,
        sample_rate: row.get(12)?,
        bit_depth: row.get(13)?,
        bitrate_kbps: row.get(14)?,
        play_count: row.get::<_, i64>(15)?.max(0) as u64,
        last_played_at: row.get(16)?,
        is_favorite: row.get::<_, i64>(17)? != 0,
        artwork_path: artwork_str.map(PathBuf::from),
        ambient_rgb,
        ambient_secondary_rgb,
        file_mtime: row.get(25)?,
    })
}

const SELECT_TRACK_COLS: &str = "
    id, path, title, artist, album, album_artist,
    track_number, disc_number, year, genre,
    duration_secs, format, sample_rate, bit_depth, bitrate_kbps,
    play_count, last_played_at, is_favorite, artwork_path,
    ambient_r, ambient_g, ambient_b,
    ambient2_r, ambient2_g, ambient2_b,
    file_mtime
";

impl Database {
    pub fn upsert_track(&self, track: &Track) -> Result<i64> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let path_str = track.path.to_string_lossy();
        let art_str = track
            .artwork_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned());
        let (ar, ag, ab) = track
            .ambient_rgb
            .map(|c| (Some(c[0]), Some(c[1]), Some(c[2])))
            .unwrap_or((None, None, None));
        let (a2r, a2g, a2b) = track
            .ambient_secondary_rgb
            .map(|c| (Some(c[0]), Some(c[1]), Some(c[2])))
            .unwrap_or((None, None, None));

        conn.execute(
            r#"
            INSERT INTO tracks (
                path, title, artist, album, album_artist,
                track_number, disc_number, year, genre,
                duration_secs, format, sample_rate, bit_depth, bitrate_kbps,
                play_count, last_played_at, is_favorite, artwork_path,
                ambient_r, ambient_g, ambient_b,
                ambient2_r, ambient2_g, ambient2_b,
                file_mtime
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5,
                ?6, ?7, ?8, ?9,
                ?10, ?11, ?12, ?13, ?14,
                ?15, ?16, ?17, ?18,
                ?19, ?20, ?21,
                ?22, ?23, ?24,
                ?25
            )
            ON CONFLICT(path) DO UPDATE SET
                title = excluded.title,
                artist = excluded.artist,
                album = excluded.album,
                album_artist = excluded.album_artist,
                track_number = excluded.track_number,
                disc_number = excluded.disc_number,
                year = excluded.year,
                genre = excluded.genre,
                duration_secs = excluded.duration_secs,
                format = excluded.format,
                sample_rate = excluded.sample_rate,
                bit_depth = excluded.bit_depth,
                bitrate_kbps = excluded.bitrate_kbps,
                artwork_path = COALESCE(excluded.artwork_path, tracks.artwork_path),
                ambient_r = COALESCE(excluded.ambient_r, tracks.ambient_r),
                ambient_g = COALESCE(excluded.ambient_g, tracks.ambient_g),
                ambient_b = COALESCE(excluded.ambient_b, tracks.ambient_b),
                ambient2_r = COALESCE(excluded.ambient2_r, tracks.ambient2_r),
                ambient2_g = COALESCE(excluded.ambient2_g, tracks.ambient2_g),
                ambient2_b = COALESCE(excluded.ambient2_b, tracks.ambient2_b),
                file_mtime = excluded.file_mtime
            "#,
            params![
                path_str.as_ref(),
                track.title,
                track.artist,
                track.album,
                track.album_artist,
                track.track_number,
                track.disc_number,
                track.year,
                track.genre,
                track.duration_secs,
                track.format,
                track.sample_rate,
                track.bit_depth,
                track.bitrate_kbps,
                track.play_count as i64,
                track.last_played_at,
                if track.is_favorite { 1i64 } else { 0i64 },
                art_str,
                ar,
                ag,
                ab,
                a2r,
                a2g,
                a2b,
                track.file_mtime,
            ],
        )?;

        let id: i64 = conn.query_row(
            "SELECT id FROM tracks WHERE path = ?1",
            params![path_str.as_ref()],
            |r| r.get(0),
        )?;
        Ok(id)
    }

    pub fn get_track_mtime(&self, path: &Path) -> Result<Option<i64>> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let path_str = path.to_string_lossy();
        let mtime = conn
            .query_row(
                "SELECT file_mtime FROM tracks WHERE path = ?1",
                params![path_str.as_ref()],
                |r| r.get(0),
            )
            .optional()?;
        Ok(mtime)
    }

    pub fn list_all_tracks(&self) -> Result<Vec<Track>> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let sql = format!(
            "SELECT {SELECT_TRACK_COLS} FROM tracks ORDER BY play_count DESC, LOWER(title) ASC"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map([], row_to_track)?;
        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        Ok(result)
    }

    pub fn increment_play_count(&self, track_id: i64) -> Result<u64> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let ts = now_unix();
        conn.execute(
            "UPDATE tracks SET play_count = play_count + 1, last_played_at = ?2 WHERE id = ?1",
            params![track_id, ts],
        )?;
        let count: i64 = conn.query_row(
            "SELECT play_count FROM tracks WHERE id = ?1",
            params![track_id],
            |r| r.get(0),
        )?;
        Ok(count.max(0) as u64)
    }

    pub fn set_favorite(&self, track_id: i64, is_favorite: bool) -> Result<()> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        conn.execute(
            "UPDATE tracks SET is_favorite = ?2 WHERE id = ?1",
            params![track_id, if is_favorite { 1i64 } else { 0i64 }],
        )?;
        Ok(())
    }

    pub fn remove_missing_under_roots(
        &self,
        found_paths: &HashSet<PathBuf>,
        scanned_roots: &[&Path],
        protected_roots: &[&Path],
    ) -> Result<usize> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let mut stmt = conn.prepare("SELECT id, path FROM tracks")?;
        let existing: Vec<(i64, PathBuf)> = stmt
            .query_map([], |r| {
                let id: i64 = r.get(0)?;
                let p: String = r.get(1)?;
                Ok((id, PathBuf::from(p)))
            })?
            .filter_map(|r| r.ok())
            .collect();
        drop(stmt);

        let mut removed = 0;
        for (id, path) in existing {
            if !found_paths.contains(&path)
                && scanned_roots.iter().any(|root| path.starts_with(root))
                && !protected_roots.iter().any(|root| path.starts_with(root))
                && matches!(path.try_exists(), Ok(false))
            {
                conn.execute("DELETE FROM tracks WHERE id = ?1", params![id])?;
                removed += 1;
            }
        }
        Ok(removed)
    }

    pub fn remove_tracks_under_folder(&self, folder: &Path) -> Result<usize> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let mut stmt = conn.prepare("SELECT id, path FROM tracks")?;
        let existing: Vec<(i64, PathBuf)> = stmt
            .query_map([], |r| {
                let id: i64 = r.get(0)?;
                let p: String = r.get(1)?;
                Ok((id, PathBuf::from(p)))
            })?
            .filter_map(|r| r.ok())
            .collect();
        drop(stmt);

        let mut removed = 0;
        for (id, path) in existing {
            if path.starts_with(folder) {
                conn.execute("DELETE FROM tracks WHERE id = ?1", params![id])?;
                removed += 1;
            }
        }
        Ok(removed)
    }
}
