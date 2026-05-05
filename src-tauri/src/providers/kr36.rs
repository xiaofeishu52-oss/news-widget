//! 36Kr AI channel provider — see Task 2.4 for full implementation.

use async_trait::async_trait;

use crate::providers::{NewsItem, ProviderError, SourceProvider};

pub struct Kr36Source;

impl Kr36Source {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl SourceProvider for Kr36Source {
    fn id(&self) -> &'static str {
        "kr36"
    }
    fn display_name(&self) -> &'static str {
        "36氪 AI"
    }
    async fn fetch(&self, _config: &serde_json::Value) -> Result<Vec<NewsItem>, ProviderError> {
        Err(ProviderError::Parse("kr36 fetch not yet implemented (Task 2.4)".into()))
    }
}
