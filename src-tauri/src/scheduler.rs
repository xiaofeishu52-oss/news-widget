//! Per-source refresh loop with exponential backoff.
//!
//! Each enabled source gets one Tokio task that loops:
//!   provider.fetch() → DB upsert → emit `news_updated` (only if rows
//!   actually landed) → sleep `refresh_interval_sec` → repeat.
//!
//! On error the task uses an exponential backoff (60s, 120s, 240s, … up
//! to 30 min) so a single broken source never busy-loops the network.
//!
//! Spec ref: §6.3.

use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use tauri::{AppHandle, Emitter, Manager};

use crate::db::{queries, Db};
use crate::providers::{registry, ProviderError, SourceProvider};

/// Lower bound for the backoff window.
const BACKOFF_INITIAL: Duration = Duration::from_secs(60);
/// Upper bound — refusing to wait longer than this even after many
/// consecutive failures keeps a recovered source visible in < 30 min.
const BACKOFF_MAX: Duration = Duration::from_secs(1800);

/// Mutable backoff state owned by a single source loop.
#[derive(Debug, Clone)]
pub struct BackoffState {
    current: Duration,
}

impl Default for BackoffState {
    fn default() -> Self {
        Self {
            current: BACKOFF_INITIAL,
        }
    }
}

impl BackoffState {
    /// How long to sleep before the next retry.
    pub fn current(&self) -> Duration {
        self.current
    }
    /// Record a failed attempt: double the wait, capped at 30 min.
    pub fn fail(&mut self) {
        self.current = (self.current * 2).min(BACKOFF_MAX);
    }
    /// Record a successful attempt: reset to the initial window.
    pub fn success(&mut self) {
        self.current = BACKOFF_INITIAL;
    }
}

/// Drive one source forever. Owned by a `tokio::spawn` task; the
/// `AppHandle` clone is what lets us reach DB and emit events.
pub async fn schedule_one(
    app: AppHandle,
    provider: Arc<dyn SourceProvider>,
    config: serde_json::Value,
    refresh_interval_sec: u64,
) {
    let id = provider.id();
    let mut backoff = BackoffState::default();

    tracing::info!(
        source = id,
        interval_s = refresh_interval_sec,
        "loop started"
    );

    loop {
        // Wrap the provider call in `tokio::spawn` so a panic inside
        // any provider (e.g. a panicking `unwrap()` on a malformed
        // upstream response) is contained: the runtime catches it and
        // we observe it as `JoinError::is_panic()`. Without this, an
        // unwound panic would propagate up `schedule_one` and kill
        // this entire source loop until the next app restart.
        let provider_for_task = provider.clone();
        let config_for_task = config.clone();
        let join =
            tokio::spawn(async move { provider_for_task.fetch(&config_for_task).await }).await;
        let result: Result<_, ProviderError> = match join {
            Ok(r) => r,
            Err(e) if e.is_panic() => {
                tracing::error!(source = id, error = ?e, "provider PANICKED");
                Err(ProviderError::Parse(format!("provider panic: {e}")))
            }
            Err(e) => {
                tracing::error!(source = id, error = ?e, "provider task cancelled");
                Err(ProviderError::Parse(format!("task cancelled: {e}")))
            }
        };
        let now = Utc::now().timestamp();
        match result {
            Ok(items) => {
                let inserted = {
                    let db = app.state::<Db>();
                    let conn = db.0.lock().unwrap();
                    let n = queries::insert_items(&conn, id, &items).unwrap_or(0);
                    let _ = queries::update_source_status(&conn, id, now, None);
                    n
                };
                tracing::info!(source = id, fetched = items.len(), inserted, "fetch ok");
                if inserted > 0 {
                    let _ = app.emit("news_updated", id);
                }
                backoff.success();
                tokio::time::sleep(Duration::from_secs(refresh_interval_sec)).await;
            }
            Err(e) => {
                let msg = e.to_string();
                tracing::warn!(source = id, error = %msg, "fetch failed");
                {
                    let db = app.state::<Db>();
                    let conn = db.0.lock().unwrap();
                    let _ = queries::update_source_status(&conn, id, now, Some(&msg));
                }
                let _ = app.emit("source_error", (id.to_string(), msg));
                let wait = backoff.current();
                backoff.fail();
                tokio::time::sleep(wait).await;
            }
        }
    }
}

/// Spawn one loop per enabled source. Called once from the setup hook.
/// Sources whose id isn't in the registry are silently ignored — that
/// makes it safe to seed extra DB rows ahead of adding their providers.
pub fn start_all(app: AppHandle) {
    let sources = {
        let db = app.state::<Db>();
        let conn = db.0.lock().unwrap();
        queries::get_sources(&conn).unwrap_or_default()
    };
    let registry = registry();

    let mut spawned = 0usize;
    for src in sources {
        if !src.enabled {
            tracing::info!(source = %src.id, "disabled, skipping");
            continue;
        }
        let Some(provider) = registry.get(src.id.as_str()).cloned() else {
            tracing::warn!(source = %src.id, "no registered provider, skipping");
            continue;
        };
        let config: serde_json::Value =
            serde_json::from_str(&src.config_json).unwrap_or(serde_json::json!({}));
        let interval = src.refresh_interval_sec.max(60) as u64;
        let app_clone = app.clone();
        // Use Tauri's async_runtime wrapper rather than `tokio::spawn`:
        // the setup hook runs on the main thread before any Tokio runtime
        // is bound, so `tokio::spawn` panics with
        // "there is no reactor running" here. The wrapper lazily attaches
        // to (or initialises) the runtime that backs Tauri's command
        // handlers, and the spawned future then sees a normal Tokio
        // context — including `tokio::time::sleep` used inside the loop.
        tauri::async_runtime::spawn(async move {
            schedule_one(app_clone, provider, config, interval).await;
        });
        spawned += 1;
    }
    tracing::info!(spawned, "scheduler started");
}
