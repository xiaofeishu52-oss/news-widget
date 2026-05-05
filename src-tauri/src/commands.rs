//! Tauri IPC commands exposed to the webview. Spec ref: §7.
//!
//! Each handler is a thin wrapper around `db::queries` or the provider
//! registry; all database errors are stringified so the webview gets
//! plain JS-side `Error` objects rather than opaque Rust debug output.

use chrono::Utc;
use futures_util::future::join_all;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::db::queries::{self, SourceConfig, StoredNewsItem};
use crate::db::Db;
use crate::providers::registry;

#[tauri::command]
pub fn get_news(
    db: State<Db>,
    source_id: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<StoredNewsItem>, String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    queries::get_news(&conn, source_id.as_deref(), limit.unwrap_or(50)).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_sources(db: State<Db>) -> Result<Vec<SourceConfig>, String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    queries::get_sources(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_source(
    db: State<Db>,
    id: String,
    enabled: bool,
    refresh_interval_sec: i64,
) -> Result<(), String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    queries::update_source_config(&conn, &id, enabled, refresh_interval_sec)
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct RefreshResult {
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
}

/// User-initiated refresh. Runs all enabled sources concurrently — in
/// parallel with the background scheduler loops, which is safe because
/// the DB upsert is idempotent (INSERT OR IGNORE on the UNIQUE key).
/// Emits `refresh_progress` once per completed source so the UI can
/// render a progress bar.
#[tauri::command]
pub async fn refresh_all(app: AppHandle) -> Result<RefreshResult, String> {
    // Snapshot the enabled sources first — we don't want to hold the DB
    // lock across the network fetches.
    let sources = {
        let db = app.state::<Db>();
        let conn = db.0.lock().map_err(|e| e.to_string())?;
        queries::get_sources(&conn).map_err(|e| e.to_string())?
    };
    let enabled: Vec<SourceConfig> = sources.into_iter().filter(|s| s.enabled).collect();
    let total = enabled.len();
    let registry = registry();

    let _ = app.emit("refresh_progress", (0_usize, total));

    // Build one future per enabled source.
    let mut tasks = Vec::with_capacity(total);
    for src in enabled {
        let Some(provider) = registry.get(src.id.as_str()).cloned() else {
            continue;
        };
        let config: serde_json::Value =
            serde_json::from_str(&src.config_json).unwrap_or(serde_json::json!({}));
        tasks.push(async move {
            let result = provider.fetch(&config).await;
            (src.id, result)
        });
    }
    let results = join_all(tasks).await;

    let mut succeeded = 0usize;
    let mut failed = 0usize;
    let completed_total = results.len();
    for (i, (id, result)) in results.into_iter().enumerate() {
        let now = Utc::now().timestamp();
        match result {
            Ok(items) => {
                let inserted = {
                    let db = app.state::<Db>();
                    let conn = db.0.lock().map_err(|e| e.to_string())?;
                    let n = queries::insert_items(&conn, &id, &items).unwrap_or(0);
                    let _ = queries::update_source_status(&conn, &id, now, None);
                    n
                };
                if inserted > 0 {
                    let _ = app.emit("news_updated", &id);
                }
                succeeded += 1;
            }
            Err(e) => {
                let msg = e.to_string();
                {
                    let db = app.state::<Db>();
                    let conn = db.0.lock().map_err(|e| e.to_string())?;
                    let _ = queries::update_source_status(&conn, &id, now, Some(&msg));
                }
                let _ = app.emit("source_error", (id.clone(), msg));
                failed += 1;
            }
        }
        let _ = app.emit("refresh_progress", (i + 1, completed_total));
    }

    Ok(RefreshResult {
        total,
        succeeded,
        failed,
    })
}

/// Open a URL in the user's default browser via the opener plugin.
#[tauri::command]
pub fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(&url, None::<&str>)
        .map_err(|e| e.to_string())
}
