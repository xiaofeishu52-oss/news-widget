pub mod commands;
pub mod db;
pub mod logging;
pub mod providers;
pub mod scheduler;

#[cfg(target_os = "macos")]
mod macos_window;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Keep the WorkerGuard alive for the whole process — dropping it
    // would shut down the background log appender and lose the file
    // sink. We deliberately bind to a non-`_` name; see logging.rs.
    let _log_guard = logging::init();

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(|app| {
            // 1. Initialize SQLite at the platform's app-data dir.
            let db_path = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("resolve app_data_dir: {e}"))?
                .join("news.sqlite");
            let database =
                db::Db::init(&db_path).map_err(|e| format!("init sqlite at {db_path:?}: {e}"))?;
            tracing::info!(path = %db_path.display(), "sqlite initialized");
            app.manage(database);

            // 2. Position and style the main window.
            let window = app
                .get_webview_window("main")
                .ok_or("main window not found")?;

            #[cfg(target_os = "macos")]
            {
                if let Some((sw, sh)) = macos_window::main_screen_visible_size() {
                    // Target ~1/6 of screen width, clamped to a reasonable range.
                    let target_w = (sw / 6.0).clamp(280.0, 480.0);
                    let target_h = (target_w * 1.4).clamp(320.0, 600.0);
                    let _ = window.set_size(tauri::LogicalSize::new(target_w, target_h));
                    tracing::info!(sw, sh, target_w, target_h, "sized main window");
                }

                // Apply the persisted window corner (falls back to
                // top-center default if nothing was saved yet).
                let corner = {
                    let db = app.state::<db::Db>();
                    let conn = db.0.lock();
                    match conn {
                        Ok(conn) => db::queries::get_setting(&conn, "app")
                            .ok()
                            .flatten()
                            .and_then(|s| serde_json::from_str::<commands::AppSettings>(&s).ok())
                            .map(|s| s.window_corner)
                            .unwrap_or_else(|| "top-center".to_string()),
                        Err(_) => "top-center".to_string(),
                    }
                };
                commands::apply_window_corner_public(&window, &corner);

                // Apply desktop-widget styling.
                match window.ns_window() {
                    Ok(ns_window) => unsafe {
                        if let Err(e) = macos_window::apply_widget_style(ns_window) {
                            tracing::warn!(
                                error = %e,
                                "failed to apply widget style; window degraded to normal level"
                            );
                        }
                    },
                    Err(e) => {
                        tracing::warn!(error = %e, "could not obtain NSWindow handle");
                    }
                }
            }

            // 3. Boot the per-source scheduler loops. Each enabled source
            //    becomes one tokio task that fetches → upserts → emits.
            scheduler::start_all(app.handle().clone());

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_news,
            commands::get_sources,
            commands::update_source,
            commands::refresh_all,
            commands::open_url,
            commands::open_log_dir,
            commands::get_app_settings,
            commands::update_app_settings,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
