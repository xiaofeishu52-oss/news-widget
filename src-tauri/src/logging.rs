//! Tracing setup: stdout + daily-rotated file in
//! `~/Library/Logs/news-widget/`.
//!
//! Spec ref: M5 Task 5.1.
//!
//! IMPORTANT: `init()` returns a `WorkerGuard`. The caller MUST keep it
//! alive for the entire process lifetime — when the guard drops, the
//! background appender thread shuts down and any buffered log lines are
//! flushed. If you `let _ = logging::init();` you'll lose the file
//! sink, because `_` drops immediately at end-of-statement.

use std::path::PathBuf;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

/// Returns the directory we write rotated log files to. Caller owns
/// directory creation; `init()` does it eagerly so subsequent
/// `open_log_dir` IPC calls don't race.
pub fn log_dir() -> PathBuf {
    if let Some(home) = dirs::home_dir() {
        home.join("Library").join("Logs").join("news-widget")
    } else {
        // Fallback for headless / weird environments — keeps the app
        // bootable instead of erroring out on a missing $HOME.
        std::env::temp_dir().join("news-widget-logs")
    }
}

/// Install the global tracing subscriber with two layers:
/// - stdout (compact, ANSI on) for `pnpm tauri dev` foregrounds
/// - daily-rotated file (no ANSI) for production / autostart sessions
///
/// Filter precedence: `RUST_LOG` env var → fallback to
/// `info,news_widget_app_lib=debug`.
pub fn init() -> WorkerGuard {
    let dir = log_dir();
    // Best-effort directory create; an mkdir failure is logged via
    // stdout because the file appender will silently no-op anyway.
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("[logging] failed to create log dir {dir:?}: {e}");
    }

    let file_appender = tracing_appender::rolling::daily(&dir, "app.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,news_widget_app_lib=debug"));

    // .try_init() instead of .init() so that test harnesses that import
    // this module multiple times don't panic on the second call.
    let _ = tracing_subscriber::registry()
        .with(env_filter)
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(std::io::stdout)
                .with_target(false)
                .compact(),
        )
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(non_blocking)
                .with_target(false)
                .with_ansi(false),
        )
        .try_init();

    tracing::info!(dir = %dir.display(), "logging initialized");
    guard
}
