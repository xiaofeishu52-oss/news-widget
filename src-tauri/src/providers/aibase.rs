//! AIbase Daily provider — see Task 2.5 for full implementation.

use async_trait::async_trait;

use crate::providers::{NewsItem, ProviderError, SourceProvider};

pub struct AIbaseSource;

impl AIbaseSource {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl SourceProvider for AIbaseSource {
    fn id(&self) -> &'static str {
        "aibase"
    }
    fn display_name(&self) -> &'static str {
        "AIbase Daily"
    }
    async fn fetch(&self, _config: &serde_json::Value) -> Result<Vec<NewsItem>, ProviderError> {
        Err(ProviderError::Parse("aibase fetch not yet implemented (Task 2.5)".into()))
    }
}
