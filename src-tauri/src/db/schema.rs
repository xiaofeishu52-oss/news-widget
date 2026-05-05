//! SQLite schema and seed data. Spec ref: section 5.
//!
//! Adjustment vs. plan: `news_items.published_at` is NULLABLE because the
//! M0 spike report found 3 of 5 sources (36kr / AIbase / ai-bot.cn) do not
//! expose a per-item publication timestamp on their list pages. The spec's
//! UI sort falls back to `fetched_at` when `published_at` is NULL — see
//! `2026-05-04-news-widget-s1-design.md` §5 + `2026-05-04-m0-spike-report.md`.

pub const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS sources (
    id                   TEXT PRIMARY KEY,
    name                 TEXT NOT NULL,
    kind                 TEXT NOT NULL,
    config_json          TEXT,
    enabled              INTEGER NOT NULL DEFAULT 1,
    refresh_interval_sec INTEGER NOT NULL DEFAULT 3600,
    last_fetched_at      INTEGER,
    last_error           TEXT
);

CREATE TABLE IF NOT EXISTS news_items (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    source_id    TEXT    NOT NULL,
    external_id  TEXT    NOT NULL,
    title        TEXT    NOT NULL,
    url          TEXT    NOT NULL,
    summary      TEXT,
    published_at INTEGER,
    fetched_at   INTEGER NOT NULL,
    UNIQUE(source_id, external_id),
    FOREIGN KEY (source_id) REFERENCES sources(id) ON DELETE CASCADE
);

-- Sort indices: published_at first (DESC, NULLs last), source-scoped variant.
CREATE INDEX IF NOT EXISTS idx_news_published
    ON news_items(published_at DESC);
CREATE INDEX IF NOT EXISTS idx_news_fetched
    ON news_items(fetched_at DESC);
CREATE INDEX IF NOT EXISTS idx_news_source_published
    ON news_items(source_id, published_at DESC);

CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#;

/// (id, display_name, kind) — kept tiny to mirror spec §6.4. Per-source
/// refresh intervals come from the M0 cheat sheet but live in
/// `seed_defaults` so they can be tweaked without touching this list.
pub const DEFAULT_SOURCES: &[(&str, &str, &str)] = &[
    ("hackernews", "Hacker News", "http"),
    ("arxiv", "arXiv cs.AI", "http"),
    ("kr36", "36氪 AI", "http"),
    ("aibase", "AIbase Daily", "http"),
    ("aibotcn", "AI 工具集", "http"),
    ("hfpapers", "HF Papers", "http"),
];

/// Per-source default refresh interval in seconds. Values come from the M0
/// spike report's per-source notes (`docs/.../2026-05-04-m0-spike-report.md`).
pub fn default_refresh_interval_sec(source_id: &str) -> i64 {
    match source_id {
        "arxiv" => 86_400,    // arXiv asks for politeness; daily is plenty
        "hfpapers" => 86_400, // HF curates once per day; matching cadence
        "aibase" => 7_200,    // daily-cadence digest, 2h is generous
        _ => 3_600,
    }
}
