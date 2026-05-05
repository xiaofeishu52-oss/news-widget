//! Integration tests for the `db` module.
//!
//! Each test gets a fresh temp file via `uuid::Uuid::new_v4()` so cases
//! don't share state.

use news_widget_app_lib::db::{schema, Db};
use std::path::PathBuf;

fn temp_db_path() -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("news-widget-test-{}.sqlite", uuid::Uuid::new_v4()));
    p
}

#[test]
fn init_creates_schema_and_seeds_default_sources() {
    let path = temp_db_path();

    let db = Db::init(&path).expect("init should succeed");

    {
        let conn = db.0.lock().unwrap();

        // sources table exists and holds the 5 seeded rows
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM sources", [], |r| r.get(0))
            .expect("query sources count");
        assert_eq!(count, 5, "should have 5 seeded default sources");

        // every seeded id from schema::DEFAULT_SOURCES is present
        for (id, name, kind) in schema::DEFAULT_SOURCES {
            let row: (String, String, i64) = conn
                .query_row(
                    "SELECT name, kind, refresh_interval_sec FROM sources WHERE id = ?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .unwrap_or_else(|e| panic!("source {id} missing: {e}"));
            assert_eq!(row.0, *name);
            assert_eq!(row.1, *kind);
            assert_eq!(row.2, schema::default_refresh_interval_sec(id));
        }

        // news_items exists and starts empty
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM news_items", [], |r| r.get(0))
            .expect("query news_items count");
        assert_eq!(count, 0);

        // settings exists
        let _: i64 = conn
            .query_row("SELECT COUNT(*) FROM settings", [], |r| r.get(0))
            .expect("settings table should exist");
    }

    drop(db);
    std::fs::remove_file(&path).ok();
}

#[test]
fn init_is_idempotent_on_existing_file() {
    let path = temp_db_path();

    // First init creates the file + seeds defaults.
    let db1 = Db::init(&path).expect("first init");
    drop(db1);

    // Second init must succeed without errors and not duplicate seeds.
    let db2 = Db::init(&path).expect("second init should be idempotent");
    let conn = db2.0.lock().unwrap();
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM sources", [], |r| r.get(0))
        .expect("query sources count");
    assert_eq!(count, 5, "re-init must not duplicate seeded rows");
    drop(conn);
    drop(db2);
    std::fs::remove_file(&path).ok();
}

#[test]
fn news_items_unique_constraint_blocks_duplicates() {
    let path = temp_db_path();
    let db = Db::init(&path).expect("init");
    let conn = db.0.lock().unwrap();

    // Insert one row referencing the seeded `hackernews` source.
    conn.execute(
        "INSERT INTO news_items \
           (source_id, external_id, title, url, summary, published_at, fetched_at) \
         VALUES (?1, ?2, ?3, ?4, NULL, NULL, ?5)",
        rusqlite::params!["hackernews", "ext-1", "T", "https://x", 1_700_000_000_i64],
    )
    .expect("first insert");

    // Same (source_id, external_id) must violate UNIQUE.
    let dupe = conn.execute(
        "INSERT INTO news_items \
           (source_id, external_id, title, url, summary, published_at, fetched_at) \
         VALUES (?1, ?2, ?3, ?4, NULL, NULL, ?5)",
        rusqlite::params!["hackernews", "ext-1", "T2", "https://x2", 1_700_000_001_i64],
    );
    assert!(
        dupe.is_err(),
        "UNIQUE(source_id, external_id) must reject duplicate"
    );

    // But the same external_id under a different source is allowed.
    conn.execute(
        "INSERT INTO news_items \
           (source_id, external_id, title, url, summary, published_at, fetched_at) \
         VALUES (?1, ?2, ?3, ?4, NULL, NULL, ?5)",
        rusqlite::params!["arxiv", "ext-1", "T", "https://y", 1_700_000_000_i64],
    )
    .expect("same external_id under different source must be allowed");

    drop(conn);
    drop(db);
    std::fs::remove_file(&path).ok();
}
