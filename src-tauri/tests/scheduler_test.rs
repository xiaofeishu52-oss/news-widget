//! Tests for the BackoffState invariants. The end-to-end schedule_one
//! loop is exercised by `pnpm tauri dev` in M2 acceptance — it requires
//! a live AppHandle, which is awkward to fake here.

use std::time::Duration;

use news_widget_app_lib::scheduler::BackoffState;

#[test]
fn default_starts_at_60s() {
    let s = BackoffState::default();
    assert_eq!(s.current(), Duration::from_secs(60));
}

#[test]
fn fail_doubles_each_call() {
    let mut s = BackoffState::default();
    assert_eq!(s.current(), Duration::from_secs(60));
    s.fail();
    assert_eq!(s.current(), Duration::from_secs(120));
    s.fail();
    assert_eq!(s.current(), Duration::from_secs(240));
    s.fail();
    assert_eq!(s.current(), Duration::from_secs(480));
}

#[test]
fn success_resets_to_initial() {
    let mut s = BackoffState::default();
    s.fail();
    s.fail();
    s.fail();
    assert_eq!(s.current(), Duration::from_secs(480));
    s.success();
    assert_eq!(s.current(), Duration::from_secs(60));
}

#[test]
fn fail_caps_at_30_min() {
    let mut s = BackoffState::default();
    // 60s -> 120 -> 240 -> 480 -> 960 -> 1800 (capped) -> stays 1800.
    for _ in 0..20 {
        s.fail();
    }
    assert_eq!(s.current(), Duration::from_secs(1800));
}

#[test]
fn fail_then_success_then_fail_returns_to_doubling_from_initial() {
    let mut s = BackoffState::default();
    s.fail(); // 120
    s.fail(); // 240
    s.success(); // back to 60
    s.fail(); // 120
    assert_eq!(s.current(), Duration::from_secs(120));
}
