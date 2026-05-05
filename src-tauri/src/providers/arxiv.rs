//! arXiv cs.AI provider — see Task 2.3 for full implementation.

use async_trait::async_trait;

use crate::providers::{NewsItem, ProviderError, SourceProvider};

pub struct ArxivSource;

impl ArxivSource {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl SourceProvider for ArxivSource {
    fn id(&self) -> &'static str {
        "arxiv"
    }
    fn display_name(&self) -> &'static str {
        "arXiv cs.AI"
    }
    async fn fetch(&self, _config: &serde_json::Value) -> Result<Vec<NewsItem>, ProviderError> {
        Err(ProviderError::Parse("arxiv fetch not yet implemented (Task 2.3)".into()))
    }
}
