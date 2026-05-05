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

/// Reveal the log directory in Finder. Used by the SettingsPanel
/// "打开日志目录" button so users can grab logs for bug reports without
/// having to know the `~/Library/Logs/...` path.
#[tauri::command]
pub fn open_log_dir(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dir = crate::logging::log_dir();
    // Re-create defensively in case the user nuked the folder between
    // app boot and clicking the button.
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct AppSettings {
    /// One of: "top-left" | "top-right" | "bottom-left" | "bottom-right" | "top-center"
    pub window_corner: String,
    pub autostart: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        // Matches the M1 boot-time placement so first open stays put.
        Self {
            window_corner: "top-center".into(),
            autostart: false,
        }
    }
}

#[tauri::command]
pub fn get_app_settings(db: State<Db>) -> Result<AppSettings, String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    let json = queries::get_setting(&conn, "app").map_err(|e| e.to_string())?;
    // A missing row OR a malformed blob (e.g. schema migration) both
    // degrade to Default rather than blowing up the settings UI.
    Ok(json
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default())
}

#[tauri::command]
pub fn update_app_settings(
    app: AppHandle,
    db: State<Db>,
    settings: AppSettings,
) -> Result<(), String> {
    {
        let conn = db.0.lock().map_err(|e| e.to_string())?;
        let s = serde_json::to_string(&settings).map_err(|e| e.to_string())?;
        queries::set_setting(&conn, "app", &s).map_err(|e| e.to_string())?;
    }

    // Immediately apply — window position first so the user sees the
    // change the moment they hit save.
    if let Some(window) = app.get_webview_window("main") {
        apply_window_corner(&window, &settings.window_corner);
    }

    // Autostart plugin: on macOS this installs/removes a LaunchAgent.
    // Failure here is non-fatal — we've already persisted the choice.
    use tauri_plugin_autostart::ManagerExt;
    let autostart_manager = app.autolaunch();
    let _ = if settings.autostart {
        autostart_manager.enable()
    } else {
        autostart_manager.disable()
    };

    Ok(())
}

/// Re-position the main window to the requested corner of the visible
/// screen frame (i.e. excluding the menu bar). No-op on non-macOS.
#[cfg(target_os = "macos")]
fn apply_window_corner(window: &tauri::WebviewWindow, corner: &str) {
    let Some((sw, sh)) = crate::macos_window::main_screen_visible_size() else {
        return;
    };
    // outer_size() is in physical pixels; convert to logical via the
    // active scale factor so the math matches the LogicalPosition below.
    let sf = window.scale_factor().unwrap_or(1.0);
    let (w, h) = window
        .outer_size()
        .map(|s| (s.width as f64 / sf, s.height as f64 / sf))
        .unwrap_or((320.0, 448.0));
    let pad = 16.0;
    let (x, y) = match corner {
        "top-left" => (pad, pad),
        "top-right" => (sw - w - pad, pad),
        "bottom-left" => (pad, sh - h - pad),
        "bottom-right" => (sw - w - pad, sh - h - pad),
        // "top-center" (M1 default) and any unknown value fall here.
        _ => (((sw - w) / 2.0).max(0.0), pad),
    };
    let _ = window.set_position(tauri::LogicalPosition::new(x, y));
}

#[cfg(not(target_os = "macos"))]
fn apply_window_corner(_window: &tauri::WebviewWindow, _corner: &str) {}

/// Public alias used by `lib.rs` at startup to re-apply the persisted
/// corner — kept separate from the IPC handler path so that the module
/// export surface stays explicit.
pub fn apply_window_corner_public(window: &tauri::WebviewWindow, corner: &str) {
    apply_window_corner(window, corner);
}
