//! ai-bot.cn provider — see Task 2.6 for full implementation.

use async_trait::async_trait;

use crate::providers::{NewsItem, ProviderError, SourceProvider};

pub struct AiBotCnSource;

impl AiBotCnSource {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl SourceProvider for AiBotCnSource {
    fn id(&self) -> &'static str {
        "aibotcn"
    }
    fn display_name(&self) -> &'static str {
        "AI 工具集"
    }
    async fn fetch(&self, _config: &serde_json::Value) -> Result<Vec<NewsItem>, ProviderError> {
        Err(ProviderError::Parse("aibotcn fetch not yet implemented (Task 2.6)".into()))
    }
}
