//! Database module: opens (or creates) the SQLite file, runs the schema,
//! and seeds the 5 default sources. The connection lives behind a `Mutex`
//! and is registered with Tauri as managed state.
//!
//! Spec ref: §5. M0 spike report drives per-source refresh intervals.

pub mod queries;
pub mod schema;

use rusqlite::Connection;
use std::path::Path;
use std::sync::Mutex;

/// Owned SQLite connection guarded by a `Mutex`. Stored in Tauri state.
pub struct Db(pub Mutex<Connection>);

impl Db {
    /// Open or create the DB file at `path`, run the schema, and seed the
    /// 5 default sources. Idempotent — re-running on an existing file is
    /// safe because every DDL statement is `CREATE … IF NOT EXISTS` and
    /// every seed is `INSERT OR IGNORE`.
    pub fn init(path: &Path) -> rusqlite::Result<Self> {
        if let Some(parent) = path.parent() {
            // `create_dir_all` returning Err is fine when the directory already
            // exists; we ignore other errors here and let `Connection::open`
            // surface the actual problem.
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        // Sensible defaults for a desktop app: WAL for non-blocking reads
        // alongside writes, FK enforcement so seed/cascade work correctly.
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.execute_batch(schema::SCHEMA_SQL)?;
        Self::seed_defaults(&conn)?;
        Ok(Db(Mutex::new(conn)))
    }

    fn seed_defaults(conn: &Connection) -> rusqlite::Result<()> {
        for (id, name, kind) in schema::DEFAULT_SOURCES {
            let interval = schema::default_refresh_interval_sec(id);
            conn.execute(
                "INSERT OR IGNORE INTO sources \
                   (id, name, kind, config_json, enabled, refresh_interval_sec) \
                 VALUES (?1, ?2, ?3, ?4, 1, ?5)",
                rusqlite::params![id, name, kind, "{}", interval],
            )?;
        }
        Ok(())
    }
}
