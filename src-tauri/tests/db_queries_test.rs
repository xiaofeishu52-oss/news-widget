//! Integration tests for the `db::queries` DAO layer.

use chrono::{TimeZone, Utc};
use news_widget_app_lib::db::{queries, Db};
use news_widget_app_lib::providers::NewsItem;
use std::path::PathBuf;
use uuid::Uuid;

fn temp_db() -> (Db, PathBuf) {
    let mut p = std::env::temp_dir();
    p.push(format!("nw-queries-{}.sqlite", Uuid::new_v4()));
    let db = Db::init(&p).expect("init");
    (db, p)
}

fn item_with_published(eid: &str, title: &str, ts: i64) -> NewsItem {
    NewsItem {
        external_id: eid.into(),
        title: title.into(),
        url: format!("https://example.com/{eid}"),
        summary: None,
        published_at: Some(Utc.timestamp_opt(ts, 0).single().unwrap()),
    }
}

fn item_no_published(eid: &str, title: &str) -> NewsItem {
    NewsItem {
        external_id: eid.into(),
        title: title.into(),
        url: format!("https://example.com/{eid}"),
        summary: None,
        published_at: None,
    }
}

#[test]
fn insert_items_dedupes_on_external_id() {
    let (db, path) = temp_db();
    let conn = db.0.lock().unwrap();
    let items = vec![
        item_with_published("a", "First", 1_700_000_000),
        item_with_published("b", "Second", 1_700_000_001),
        item_with_published("a", "Duplicate", 1_700_000_002),
    ];
    let inserted = queries::insert_items(&conn, "hackernews", &items).unwrap();
    assert_eq!(
        inserted, 2,
        "third row collides on (source_id, external_id)"
    );

    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM news_items WHERE source_id='hackernews'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 2);
    drop(conn);
    drop(db);
    std::fs::remove_file(&path).ok();
}

#[test]
fn insert_items_persists_null_published_at() {
    let (db, path) = temp_db();
    let conn = db.0.lock().unwrap();
    queries::insert_items(&conn, "kr36", &[item_no_published("kr1", "无时间")]).unwrap();
    let pub_at: Option<i64> = conn
        .query_row(
            "SELECT published_at FROM news_items WHERE external_id='kr1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(pub_at.is_none(), "published_at must remain NULL");
    drop(conn);
    drop(db);
    std::fs::remove_file(&path).ok();
}

#[test]
fn get_news_orders_by_published_desc_with_fetched_fallback() {
    // Ensures sources without per-item timestamps mix with the rest of
    // the feed via COALESCE(published_at, fetched_at) — spec §5.
    let (db, path) = temp_db();
    let conn = db.0.lock().unwrap();

    // 3 items: 'old' (2020), 'recent' (just now), 'no-ts' (no published_at,
    // fetched_at is "now" — should rank as recent).
    queries::insert_items(
        &conn,
        "hackernews",
        &[
            item_with_published("old", "Old", 1_577_836_800), // 2020-01-01
            item_with_published("recent", "Recent", Utc::now().timestamp()),
        ],
    )
    .unwrap();
    queries::insert_items(&conn, "kr36", &[item_no_published("noTs", "No timestamp")]).unwrap();

    let got = queries::get_news(&conn, None, 10).unwrap();
    assert_eq!(got.len(), 3);
    // 'old' must be last because its published_at (2020) loses to fetched_at (now).
    assert_eq!(
        got[2].title,
        "Old",
        "got order: {:?}",
        got.iter().map(|r| &r.title).collect::<Vec<_>>()
    );
    drop(conn);
    drop(db);
    std::fs::remove_file(&path).ok();
}

#[test]
fn get_news_filters_by_source_id() {
    let (db, path) = temp_db();
    let conn = db.0.lock().unwrap();
    queries::insert_items(
        &conn,
        "hackernews",
        &[item_with_published("hn1", "HN", 1_700_000_000)],
    )
    .unwrap();
    queries::insert_items(
        &conn,
        "arxiv",
        &[item_with_published("ax1", "AX", 1_700_000_000)],
    )
    .unwrap();

    let only_arxiv = queries::get_news(&conn, Some("arxiv"), 10).unwrap();
    assert_eq!(only_arxiv.len(), 1);
    assert_eq!(only_arxiv[0].title, "AX");

    let unified = queries::get_news(&conn, None, 10).unwrap();
    assert_eq!(unified.len(), 2);
    drop(conn);
    drop(db);
    std::fs::remove_file(&path).ok();
}

#[test]
fn get_sources_returns_seeded_defaults_with_correct_typing() {
    let (db, path) = temp_db();
    let conn = db.0.lock().unwrap();
    let sources = queries::get_sources(&conn).unwrap();
    // 6 seeded sources: HN, arXiv, 36kr, AIbase, ai-bot.cn, HF Papers.
    assert_eq!(sources.len(), 6);
    for s in &sources {
        assert_eq!(s.kind, "http");
        assert!(s.enabled);
        assert!(s.refresh_interval_sec > 0);
        assert!(s.last_fetched_at.is_none()); // never fetched yet
        assert!(s.last_error.is_none());
    }
    drop(conn);
    drop(db);
    std::fs::remove_file(&path).ok();
}

#[test]
fn update_source_status_writes_timestamp_and_error() {
    let (db, path) = temp_db();
    let conn = db.0.lock().unwrap();

    queries::update_source_status(&conn, "hackernews", 1_777_000_000, None).unwrap();
    let row = queries::get_sources(&conn)
        .unwrap()
        .into_iter()
        .find(|s| s.id == "hackernews")
        .unwrap();
    assert_eq!(row.last_fetched_at, Some(1_777_000_000));
    assert!(row.last_error.is_none());

    queries::update_source_status(&conn, "hackernews", 1_777_000_001, Some("timeout")).unwrap();
    let row2 = queries::get_sources(&conn)
        .unwrap()
        .into_iter()
        .find(|s| s.id == "hackernews")
        .unwrap();
    assert_eq!(row2.last_fetched_at, Some(1_777_000_001));
    assert_eq!(row2.last_error.as_deref(), Some("timeout"));
    drop(conn);
    drop(db);
    std::fs::remove_file(&path).ok();
}

#[test]
fn settings_get_set_round_trip() {
    let (db, path) = temp_db();
    let conn = db.0.lock().unwrap();

    // Missing keys must return Ok(None), not an error.
    let none = queries::get_setting(&conn, "app").unwrap();
    assert!(none.is_none());

    // Insert.
    queries::set_setting(&conn, "app", r#"{"window_corner":"top-right"}"#).unwrap();
    let v1 = queries::get_setting(&conn, "app").unwrap();
    assert_eq!(v1.as_deref(), Some(r#"{"window_corner":"top-right"}"#));

    // Upsert via ON CONFLICT.
    queries::set_setting(&conn, "app", r#"{"window_corner":"bottom-left"}"#).unwrap();
    let v2 = queries::get_setting(&conn, "app").unwrap();
    assert_eq!(v2.as_deref(), Some(r#"{"window_corner":"bottom-left"}"#));

    drop(conn);
    drop(db);
    std::fs::remove_file(&path).ok();
}

#[test]
fn update_source_config_toggles_enabled_and_interval() {
    let (db, path) = temp_db();
    let conn = db.0.lock().unwrap();

    queries::update_source_config(&conn, "arxiv", false, 12_345).unwrap();
    let row = queries::get_sources(&conn)
        .unwrap()
        .into_iter()
        .find(|s| s.id == "arxiv")
        .unwrap();
    assert!(!row.enabled);
    assert_eq!(row.refresh_interval_sec, 12_345);
    drop(conn);
    drop(db);
    std::fs::remove_file(&path).ok();
}
