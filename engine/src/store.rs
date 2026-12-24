use anyhow::Result;
use rusqlite::{params, Connection};

use crate::types::EventRecord;

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: &str) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS events (
                id TEXT PRIMARY KEY,
                kind TEXT NOT NULL,
                title TEXT NOT NULL,
                detail TEXT NOT NULL,
                camera TEXT NOT NULL,
                media_time REAL NOT NULL,
                created_at TEXT NOT NULL,
                occupancy INTEGER NOT NULL,
                track_ids TEXT NOT NULL,
                clip_status TEXT NOT NULL,
                review TEXT
            );
            CREATE TABLE IF NOT EXISTS workflows (
                id TEXT PRIMARY KEY,
                enabled INTEGER NOT NULL
            );",
        )?;
        Ok(Self { conn })
    }

    pub fn insert(&self, event: &EventRecord) -> Result<()> {
        self.conn.execute(
            "INSERT INTO events (id, kind, title, detail, camera, media_time, created_at, occupancy, track_ids, clip_status, review)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                event.id,
                event.kind,
                event.title,
                event.detail,
                event.camera,
                event.media_time,
                event.created_at,
                event.occupancy,
                serde_json::to_string(&event.track_ids)?,
                event.clip_status,
                event.review,
            ],
        )?;
        Ok(())
    }

    pub fn list(&self) -> Result<Vec<EventRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, kind, title, detail, camera, media_time, created_at, occupancy, track_ids, clip_status, review
             FROM events ORDER BY created_at DESC LIMIT 200",
        )?;
        let rows = stmt.query_map([], |row| {
            let tracks: String = row.get(8)?;
            Ok(EventRecord {
                id: row.get(0)?,
                kind: row.get(1)?,
                title: row.get(2)?,
                detail: row.get(3)?,
                camera: row.get(4)?,
                media_time: row.get(5)?,
                created_at: row.get(6)?,
                occupancy: row.get(7)?,
                track_ids: serde_json::from_str(&tracks).unwrap_or_default(),
                clip_status: row.get(9)?,
                review: row.get(10)?,
            })
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn get(&self, id: &str) -> Result<Option<EventRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, kind, title, detail, camera, media_time, created_at, occupancy, track_ids, clip_status, review
             FROM events WHERE id = ?1",
        )?;
        let mut rows = stmt.query(params![id])?;
        let Some(row) = rows.next()? else {
            return Ok(None);
        };
        let tracks: String = row.get(8)?;
        Ok(Some(EventRecord {
            id: row.get(0)?,
            kind: row.get(1)?,
            title: row.get(2)?,
            detail: row.get(3)?,
            camera: row.get(4)?,
            media_time: row.get(5)?,
            created_at: row.get(6)?,
            occupancy: row.get(7)?,
            track_ids: serde_json::from_str(&tracks).unwrap_or_default(),
            clip_status: row.get(9)?,
            review: row.get(10)?,
        }))
    }

    pub fn set_clip(&self, id: &str, status: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE events SET clip_status = ?1 WHERE id = ?2",
            params![status, id],
        )?;
        Ok(())
    }

    pub fn workflows(&self) -> Result<std::collections::HashMap<String, bool>> {
        let mut map = crate::rules::default_workflows();
        let mut stmt = self.conn.prepare("SELECT id, enabled FROM workflows")?;
        let rows = stmt.query_map([], |row| {
            let id: String = row.get(0)?;
            let enabled: i64 = row.get(1)?;
            Ok((id, enabled != 0))
        })?;
        for row in rows.flatten() {
            if map.contains_key(&row.0) {
                map.insert(row.0, row.1);
            }
        }
        Ok(map)
    }

    pub fn set_workflow(&self, id: &str, enabled: bool) -> Result<()> {
        self.conn.execute(
            "INSERT INTO workflows (id, enabled) VALUES (?1, ?2)
             ON CONFLICT(id) DO UPDATE SET enabled = excluded.enabled",
            params![id, if enabled { 1 } else { 0 }],
        )?;
        Ok(())
    }

    pub fn set_review(&self, id: &str, review: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE events SET review = ?1 WHERE id = ?2",
            params![review, id],
        )?;
        Ok(())
    }
}
