//! Hacker News provider — see Task 2.2 for full implementation.

use async_trait::async_trait;

use crate::providers::{NewsItem, ProviderError, SourceProvider};

pub struct HackerNewsSource;

impl HackerNewsSource {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl SourceProvider for HackerNewsSource {
    fn id(&self) -> &'static str {
        "hackernews"
    }
    fn display_name(&self) -> &'static str {
        "Hacker News"
    }
    async fn fetch(&self, _config: &serde_json::Value) -> Result<Vec<NewsItem>, ProviderError> {
        Err(ProviderError::Parse("hackernews fetch not yet implemented (Task 2.2)".into()))
    }
}
