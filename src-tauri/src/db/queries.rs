//! DB queries used by the scheduler and the IPC commands.
//!
//! A small DAO layer on top of `rusqlite::Connection`. Every function takes
//! a `&Connection` so callers can hold the `Mutex` lock in their own scope
//! and decide whether to batch reads + writes.
//!
//! Spec ref: §5 (storage), §6.3 (scheduler), §7 (commands).

use chrono::Utc;
use rusqlite::{params, Connection};
use serde::Serialize;

use crate::providers::NewsItem;

/// One row from the `news_items` table, ready to be sent to the frontend.
/// Timestamps are seconds-since-epoch so the JS side can format with its
/// own locale-aware helpers.
#[derive(Debug, Clone, Serialize)]
pub struct StoredNewsItem {
    pub id: i64,
    pub source_id: String,
    pub external_id: String,
    pub title: String,
    pub url: String,
    pub summary: Option<String>,
    pub published_at: Option<i64>,
    pub fetched_at: i64,
}

/// One row from the `sources` table.
#[derive(Debug, Clone, Serialize)]
pub struct SourceConfig {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub config_json: String,
    pub enabled: bool,
    pub refresh_interval_sec: i64,
    pub last_fetched_at: Option<i64>,
    pub last_error: Option<String>,
}

/// Insert a batch of items for `source_id`, ignoring duplicates by the
/// `(source_id, external_id)` UNIQUE constraint. Returns the count of new
/// rows that actually landed.
pub fn insert_items(
    conn: &Connection,
    source_id: &str,
    items: &[NewsItem],
) -> rusqlite::Result<usize> {
    let now = Utc::now().timestamp();
    let mut stmt = conn.prepare(
        "INSERT OR IGNORE INTO news_items \
           (source_id, external_id, title, url, summary, published_at, fetched_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?;
    let mut inserted = 0usize;
    for it in items {
        let n = stmt.execute(params![
            source_id,
            it.external_id,
            it.title,
            it.url,
            it.summary,
            it.published_at.map(|d| d.timestamp()),
            now,
        ])?;
        inserted += n;
    }
    Ok(inserted)
}

/// Read the latest items, ordered by `COALESCE(published_at, fetched_at)`
/// DESC so sources without per-item timestamps still mix with the rest of
/// the feed. `source_id = None` returns the unified feed.
///
/// Spec ref: §5 — "按 published_at 排序，缺失则回退到 fetched_at".
pub fn get_news(
    conn: &Connection,
    source_id: Option<&str>,
    limit: u32,
) -> rusqlite::Result<Vec<StoredNewsItem>> {
    let mapper = |row: &rusqlite::Row| -> rusqlite::Result<StoredNewsItem> {
        Ok(StoredNewsItem {
            id: row.get(0)?,
            source_id: row.get(1)?,
            external_id: row.get(2)?,
            title: row.get(3)?,
            url: row.get(4)?,
            summary: row.get(5)?,
            published_at: row.get(6)?,
            fetched_at: row.get(7)?,
        })
    };

    let rows: Vec<StoredNewsItem> = if let Some(sid) = source_id {
        let mut stmt = conn.prepare(
            "SELECT id, source_id, external_id, title, url, summary, published_at, fetched_at \
             FROM news_items \
             WHERE source_id = ?1 \
             ORDER BY COALESCE(published_at, fetched_at) DESC \
             LIMIT ?2",
        )?;
        let collected: Vec<StoredNewsItem> = stmt
            .query_map(params![sid, limit as i64], mapper)?
            .collect::<Result<Vec<_>, _>>()?;
        collected
    } else {
        let mut stmt = conn.prepare(
            "SELECT id, source_id, external_id, title, url, summary, published_at, fetched_at \
             FROM news_items \
             ORDER BY COALESCE(published_at, fetched_at) DESC \
             LIMIT ?1",
        )?;
        let collected: Vec<StoredNewsItem> = stmt
            .query_map(params![limit as i64], mapper)?
            .collect::<Result<Vec<_>, _>>()?;
        collected
    };
    Ok(rows)
}

/// All sources, ordered by id (stable enough for UI; the settings panel
/// will impose its own order).
pub fn get_sources(conn: &Connection) -> rusqlite::Result<Vec<SourceConfig>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, kind, config_json, enabled, refresh_interval_sec, \
                last_fetched_at, last_error \
         FROM sources ORDER BY id",
    )?;
    let rows = stmt
        .query_map([], |row| {
            Ok(SourceConfig {
                id: row.get(0)?,
                name: row.get(1)?,
                kind: row.get(2)?,
                config_json: row
                    .get::<_, Option<String>>(3)?
                    .unwrap_or_else(|| "{}".to_string()),
                enabled: row.get::<_, i64>(4)? != 0,
                refresh_interval_sec: row.get(5)?,
                last_fetched_at: row.get(6)?,
                last_error: row.get(7)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Called by the scheduler after each fetch attempt — records the
/// timestamp of the attempt and the error (if any) for the settings UI.
pub fn update_source_status(
    conn: &Connection,
    source_id: &str,
    last_fetched_at: i64,
    last_error: Option<&str>,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE sources SET last_fetched_at = ?1, last_error = ?2 WHERE id = ?3",
        params![last_fetched_at, last_error, source_id],
    )?;
    Ok(())
}

/// Called by the IPC `update_source` command — toggles enabled / changes
/// the refresh interval. Returns Ok(()) even if no row matched.
pub fn update_source_config(
    conn: &Connection,
    source_id: &str,
    enabled: bool,
    refresh_interval_sec: i64,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE sources SET enabled = ?1, refresh_interval_sec = ?2 WHERE id = ?3",
        params![enabled as i64, refresh_interval_sec, source_id],
    )?;
    Ok(())
}

/// Read a key-value setting; returns Ok(None) when the key isn't set.
pub fn get_setting(conn: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    let row = conn.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        params![key],
        |r| r.get::<_, String>(0),
    );
    match row {
        Ok(v) => Ok(Some(v)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Insert or upsert a key-value setting.
pub fn set_setting(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2) \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}
