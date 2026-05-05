//! Public types for source providers. Spec ref: §6.1.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// A single news entry in its normalized in-memory form. The DB-side
/// representation is `crate::db::queries::StoredNewsItem`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewsItem {
    pub external_id: String,
    pub title: String,
    pub url: String,
    pub summary: Option<String>,
    /// `None` for sources that don't expose per-item timestamps. The UI then
    /// sorts/labels by `fetched_at` (set when the item lands in the DB).
    pub published_at: Option<DateTime<Utc>>,
}

/// Errors a provider's `fetch()` may surface to the scheduler.
#[derive(thiserror::Error, Debug)]
pub enum ProviderError {
    #[error("network error: {0}")]
    Network(String),
    #[error("parse error: {0}")]
    Parse(String),
    #[error("rate limited")]
    RateLimit,
    #[error("timeout")]
    Timeout,
    #[error("io: {0}")]
    Io(String),
}

impl From<reqwest::Error> for ProviderError {
    fn from(e: reqwest::Error) -> Self {
        if e.is_timeout() {
            ProviderError::Timeout
        } else {
            ProviderError::Network(e.to_string())
        }
    }
}

impl From<std::io::Error> for ProviderError {
    fn from(e: std::io::Error) -> Self {
        ProviderError::Io(e.to_string())
    }
}
