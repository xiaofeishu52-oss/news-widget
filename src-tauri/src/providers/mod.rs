//! `SourceProvider` trait + provider registry. Spec ref: §6.1, §6.4.

pub mod types;

pub mod aibase;
pub mod aibotcn;
pub mod arxiv;
pub mod hackernews;
pub mod hfpapers;
pub mod kr36;

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;

pub use types::{NewsItem, ProviderError};

/// Each enabled news source is implemented behind this trait. The scheduler
/// owns one boxed provider per source and calls `fetch()` on its loop.
#[async_trait]
pub trait SourceProvider: Send + Sync {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;

    /// Fetch the latest items for this source. `config` is the source's
    /// `config_json` from the DB, deserialized — providers may ignore it.
    async fn fetch(&self, config: &serde_json::Value) -> Result<Vec<NewsItem>, ProviderError>;
}

/// Build the registry of all known providers, keyed by their stable id.
/// New sources only have to be added here + as a module above.
pub fn registry() -> HashMap<&'static str, Arc<dyn SourceProvider>> {
    let mut m: HashMap<&'static str, Arc<dyn SourceProvider>> = HashMap::new();
    m.insert("hackernews", Arc::new(hackernews::HackerNewsSource::new()));
    m.insert("arxiv", Arc::new(arxiv::ArxivSource::new()));
    m.insert("kr36", Arc::new(kr36::Kr36Source::new()));
    m.insert("aibase", Arc::new(aibase::AIbaseSource::new()));
    m.insert("aibotcn", Arc::new(aibotcn::AiBotCnSource::new()));
    m.insert("hfpapers", Arc::new(hfpapers::HfPapersSource::new()));
    m
}
