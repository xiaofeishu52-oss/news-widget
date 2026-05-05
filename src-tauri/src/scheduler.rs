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

/// Inner result of a write attempt — drives whether the loop logs
/// success or backs off as if the source itself had failed. Lives in a
/// dedicated enum so the `MutexGuard` can be dropped at the end of the
/// match block (it is not `Send`, so it cannot live across the
/// post-write `.await`).
enum DbOutcome {
    Wrote(usize),
    Poisoned,
}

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
                // A poisoned mutex means a previous holder panicked
                // while it held the guard. Don't unwind the loop —
                // back off briefly and try again next tick. The lock
                // guard is scoped to its own block so it is dropped
                // before any `.await` (MutexGuard is not Send).
                let db_outcome: DbOutcome = {
                    let db = app.state::<Db>();
                    let lock = db.0.lock();
                    match lock {
                        Ok(conn) => {
                            let n = queries::insert_items(&conn, id, &items).unwrap_or_else(|e| {
                                tracing::warn!(source = id, error = %e, "insert_items failed");
                                0
                            });
                            if let Err(e) = queries::update_source_status(&conn, id, now, None) {
                                tracing::warn!(
                                    source = id,
                                    error = %e,
                                    "update_source_status failed",
                                );
                            }
                            DbOutcome::Wrote(n)
                        }
                        Err(e) => {
                            tracing::error!(source = id, error = %e, "db mutex poisoned");
                            DbOutcome::Poisoned
                        }
                    }
                };
                match db_outcome {
                    DbOutcome::Wrote(inserted) => {
                        tracing::info!(source = id, fetched = items.len(), inserted, "fetch ok");
                        if inserted > 0 {
                            let _ = app.emit("news_updated", id);
                        }
                        backoff.success();
                        tokio::time::sleep(Duration::from_secs(refresh_interval_sec)).await;
                    }
                    DbOutcome::Poisoned => {
                        backoff.fail();
                        tokio::time::sleep(backoff.current()).await;
                        continue;
                    }
                }
            }
            Err(e) => {
                let msg = e.to_string();
                tracing::warn!(source = id, error = %msg, "fetch failed");
                {
                    let db = app.state::<Db>();
                    let lock = db.0.lock();
                    match lock {
                        Ok(conn) => {
                            if let Err(e) =
                                queries::update_source_status(&conn, id, now, Some(&msg))
                            {
                                tracing::warn!(
                                    source = id,
                                    error = %e,
                                    "update_source_status (error path) failed"
                                );
                            }
                        }
                        Err(e) => {
                            tracing::error!(
                                source = id,
                                error = %e,
                                "db mutex poisoned while recording fetch error"
                            );
                        }
                    }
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
        let lock = db.0.lock();
        match lock {
            Ok(conn) => queries::get_sources(&conn).unwrap_or_else(|e| {
                tracing::error!(error = %e, "get_sources failed at boot; running with empty list");
                Vec::new()
            }),
            Err(e) => {
                tracing::error!(error = %e, "db mutex poisoned at boot; scheduler will not start any loops");
                Vec::new()
            }
        }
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
