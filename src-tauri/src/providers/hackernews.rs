//! Hacker News provider.
//!
//! Strategy (per M0 cheat sheet):
//! 1. GET `/v0/topstories.json` → array of story IDs (~500).
//! 2. Concurrently fetch the first `SCAN_LIMIT` items.
//! 3. Keep only items whose title matches the AI keyword regex (word-boundary).
//! 4. Return the first `TAKE_LIMIT` matches.
//!
//! Spec ref: §6.4. M0 spike report, §"Hacker News".

use async_trait::async_trait;
use chrono::{TimeZone, Utc};
use futures_util::future::join_all;
use once_cell::sync::Lazy;
use regex::Regex;
use serde::Deserialize;

use crate::providers::{NewsItem, ProviderError, SourceProvider};

const TOP_URL: &str = "https://hacker-news.firebaseio.com/v0/topstories.json";
const ITEM_URL_TMPL: &str = "https://hacker-news.firebaseio.com/v0/item/{}.json";

/// How many top stories to scan per refresh. M0 cheat sheet picked 100;
/// keeping it modest avoids hammering the API.
const SCAN_LIMIT: usize = 100;
/// How many AI-relevant matches to keep.
const TAKE_LIMIT: usize = 10;

/// Word-boundary AI keyword regex from M0 cheat sheet.
static AI_PATTERN: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)\b(AI|LLM|GPT|Claude|Gemini|OpenAI|Anthropic|DeepSeek|Llama|Mistral|transformer|neural network|machine learning|artificial intelligence)\b",
    )
    .expect("AI_PATTERN regex compiles at startup")
});

#[derive(Debug, Deserialize)]
struct HnItem {
    id: u64,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    time: Option<i64>,
    #[serde(rename = "type", default)]
    item_type: Option<String>,
}

pub struct HackerNewsSource {
    client: reqwest::Client,
}

impl HackerNewsSource {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .expect("reqwest client builds with default config");
        Self { client }
    }
}

impl Default for HackerNewsSource {
    fn default() -> Self {
        Self::new()
    }
}

/// Pure parser: deserialize one item JSON → `NewsItem`.
///
/// Returns `Err` if the JSON is not a story type or the required fields
/// are missing. Other item kinds (`comment`, `job`, `poll`, etc.) are
/// silently rejected here.
pub fn parse_item(json: &str) -> Result<NewsItem, ProviderError> {
    let item: HnItem =
        serde_json::from_str(json).map_err(|e| ProviderError::Parse(e.to_string()))?;
    if item.item_type.as_deref() != Some("story") {
        return Err(ProviderError::Parse("not a story".into()));
    }
    let title = item
        .title
        .ok_or_else(|| ProviderError::Parse("hn item missing title".into()))?;
    // External-link stories carry `url`; Ask HN / Show HN-without-link
    // do not — synthesize an HN permalink so the user can still click.
    let url = item
        .url
        .unwrap_or_else(|| format!("https://news.ycombinator.com/item?id={}", item.id));
    let published_at = item.time.and_then(|t| Utc.timestamp_opt(t, 0).single());
    Ok(NewsItem {
        external_id: item.id.to_string(),
        title,
        url,
        summary: None,
        published_at,
    })
}

/// Pure filter: returns the indices of titles that match the AI regex.
/// The word-boundary requirement means substrings like "aircraft" or
/// "ailment" do NOT match the bare token "AI".
pub fn filter_ai_titles<'a, I: IntoIterator<Item = &'a str>>(titles: I) -> Vec<usize> {
    titles
        .into_iter()
        .enumerate()
        .filter(|(_, t)| AI_PATTERN.is_match(t))
        .map(|(i, _)| i)
        .collect()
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
        // 1. Story-id list.
        let ids: Vec<u64> = self.client.get(TOP_URL).send().await?.json().await?;
        let ids: Vec<u64> = ids.into_iter().take(SCAN_LIMIT).collect();

        // 2. Concurrent item fetches.
        let fetches = ids.iter().map(|id| {
            let url = ITEM_URL_TMPL.replacen("{}", &id.to_string(), 1);
            let client = self.client.clone();
            async move {
                let resp = client.get(&url).send().await.ok()?;
                resp.text().await.ok()
            }
        });
        let bodies: Vec<Option<String>> = join_all(fetches).await;

        // 3. Parse + filter, preserving top-story order.
        let mut out: Vec<NewsItem> = Vec::with_capacity(TAKE_LIMIT);
        for body in bodies.into_iter().flatten() {
            if out.len() >= TAKE_LIMIT {
                break;
            }
            if let Ok(item) = parse_item(&body) {
                if AI_PATTERN.is_match(&item.title) {
                    out.push(item);
                }
            }
        }
        Ok(out)
    }
}
