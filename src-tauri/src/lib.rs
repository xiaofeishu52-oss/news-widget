pub mod commands;
pub mod db;
pub mod providers;
pub mod scheduler;

#[cfg(target_os = "macos")]
mod macos_window;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    init_tracing();

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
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
                    // Default position: horizontally centered, pinned to the
                    // top of the visible frame with a 16pt margin.
                    // M4 will expose a setting to choose top-center / corners / custom.
                    let pos_x = ((sw - target_w) / 2.0).max(0.0);
                    let pos_y = 16.0;
                    let _ = window.set_position(tauri::LogicalPosition::new(pos_x, pos_y));
                    tracing::info!(
                        sw,
                        sh,
                        target_w,
                        target_h,
                        pos_x,
                        pos_y,
                        "sized and positioned main window (top-center)"
                    );
                }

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
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn init_tracing() {
    use tracing_subscriber::{fmt, EnvFilter};
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,news_widget_app_lib=debug"));
    let _ = fmt().with_env_filter(filter).try_init();
}
