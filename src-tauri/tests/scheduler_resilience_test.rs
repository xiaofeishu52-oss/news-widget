//! Verify that a panicking provider doesn't take down the scheduler.
//!
//! `schedule_one` is an infinite loop driven by an `AppHandle`, so we
//! can't drive it directly in a unit test. Instead we exercise the
//! exact contract `schedule_one` relies on: wrapping a call in
//! `tokio::spawn` and `.await`-ing the `JoinHandle` returns
//! `Err(JoinError)` with `is_panic() == true` when the inner task
//! panics — i.e. the runtime swallowed the panic and the *outer* task
//! (our scheduler loop) keeps running.
//!
//! Spec ref: M5 Task 5.2.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use news_widget_app_lib::providers::{NewsItem, ProviderError, SourceProvider};

struct PanickingProvider {
    calls: Arc<AtomicUsize>,
}

#[async_trait]
impl SourceProvider for PanickingProvider {
    fn id(&self) -> &'static str {
        "panicker"
    }
    fn display_name(&self) -> &'static str {
        "Panicker"
    }
    async fn fetch(&self, _: &serde_json::Value) -> Result<Vec<NewsItem>, ProviderError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        panic!("intentional panic for test");
    }
}

#[tokio::test]
async fn provider_panic_is_caught_by_spawn() {
    let calls = Arc::new(AtomicUsize::new(0));
    let provider: Arc<dyn SourceProvider> = Arc::new(PanickingProvider {
        calls: calls.clone(),
    });

    let provider_clone = provider.clone();
    let join =
        tokio::spawn(async move { provider_clone.fetch(&serde_json::Value::Null).await }).await;

    // The outer task survived: we got back a Result rather than the
    // panic propagating up through the .await.
    let err = join.expect_err("spawn() must return Err for panicking inner task");
    assert!(err.is_panic(), "JoinError must report is_panic()");
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "fetch should have been entered once before panicking"
    );
}

#[tokio::test]
async fn outer_task_continues_after_panic() {
    // Concrete proof of the resilience guarantee: spawn many panicking
    // tasks back-to-back from the same outer task. If `schedule_one`
    // were affected by the panic, this loop would be cut short.
    let calls = Arc::new(AtomicUsize::new(0));
    let provider: Arc<dyn SourceProvider> = Arc::new(PanickingProvider {
        calls: calls.clone(),
    });

    for _ in 0..5 {
        let p = provider.clone();
        let _ = tokio::spawn(async move { p.fetch(&serde_json::Value::Null).await }).await;
    }

    assert_eq!(calls.load(Ordering::SeqCst), 5);
}
