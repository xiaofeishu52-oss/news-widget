//! ai-bot.cn provider — daily AI news roll-up page.
//!
//! Strategy (per M0 cheat sheet):
//! - RSS path is SKIPPED. All three RSS candidates returned a 239-char
//!   HTML stub during the spike, so probing them per refresh just wastes
//!   one HTTP RTT.
//! - HTML scrape: `div.news-content h2 > a[href]`.
//! - Encoding: ai-bot.cn omits `Content-Type: charset=...`, so reqwest's
//!   default decode (ISO-8859-1) mangles Chinese titles. We force UTF-8.
//! - external_id is sha1(title + "|" + url)[:16] — the page itself does
//!   not give us a stable per-item id and many entries link off-site.
//!
//! Spec ref: §6.4. M0 spike report, §"ai-bot.cn".

use async_trait::async_trait;
use scraper::{Html, Selector};
use sha1::{Digest, Sha1};

use crate::providers::{NewsItem, ProviderError, SourceProvider};

const URL: &str = "https://ai-bot.cn/daily-ai-news/";
const URL_PREFIX: &str = "https://ai-bot.cn";
const UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/120.0";
const ITEM_CAP: usize = 50;

pub struct AiBotCnSource {
    client: reqwest::Client,
}

impl AiBotCnSource {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .user_agent(UA)
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .expect("reqwest client builds with default config"),
        }
    }
}

impl Default for AiBotCnSource {
    fn default() -> Self {
        Self::new()
    }
}

/// 16-hex-char id derived from the title|url pair. Stable across refreshes
/// so INSERT-OR-IGNORE dedup works without a real per-item id.
pub fn make_external_id(title: &str, url: &str) -> String {
    let mut hasher = Sha1::new();
    hasher.update(title.as_bytes());
    hasher.update(b"|");
    hasher.update(url.as_bytes());
    let digest = hasher.finalize();
    // 16 hex chars = first 8 bytes — plenty for collision-free dedup
    // within a single fetch (typical N ≤ 50).
    let mut s = String::with_capacity(16);
    for b in &digest[..8] {
        use std::fmt::Write;
        let _ = write!(s, "{b:02x}");
    }
    s
}

/// Pure parser. Walks `div.news-content h2 > a[href]` in document order.
pub fn parse_page(html: &str) -> Result<Vec<NewsItem>, ProviderError> {
    let doc = Html::parse_document(html);

    let h2_sel = Selector::parse("div.news-content h2")
        .map_err(|e| ProviderError::Parse(format!("aibotcn h2 selector: {e:?}")))?;
    let a_sel = Selector::parse("a[href]")
        .map_err(|e| ProviderError::Parse(format!("aibotcn anchor selector: {e:?}")))?;

    let mut out: Vec<NewsItem> = Vec::with_capacity(ITEM_CAP);
    let mut seen = std::collections::HashSet::<String>::new();

    for h2 in doc.select(&h2_sel) {
        if out.len() >= ITEM_CAP {
            break;
        }
        let Some(a) = h2.select(&a_sel).next() else {
            continue;
        };
        let href = a.value().attr("href").unwrap_or("");
        if href.is_empty() {
            continue;
        }
        let url = if href.starts_with("http") {
            href.to_string()
        } else if href.starts_with('/') {
            format!("{URL_PREFIX}{href}")
        } else {
            continue;
        };
        let title: String = a.text().collect::<String>().trim().to_string();
        if title.chars().count() < 4 {
            continue;
        }
        let external_id = make_external_id(&title, &url);
        if !seen.insert(external_id.clone()) {
            continue;
        }
        out.push(NewsItem {
            external_id,
            title,
            url,
            summary: None,
            // Daily index has no per-item timestamp; UI sorts by fetched_at.
            published_at: None,
        });
    }

    if out.is_empty() {
        return Err(ProviderError::Parse(
            "aibotcn: 0 items after parsing div.news-content h2".into(),
        ));
    }
    Ok(out)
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
        // Force UTF-8 decode: the response carries no charset header, so
        // reqwest::Response::text() falls back to ISO-8859-1 and mangles
        // Chinese titles (M0 spike, §"ai-bot.cn / encoding gotcha").
        let bytes = self.client.get(URL).send().await?.bytes().await?;
        let body = String::from_utf8_lossy(&bytes).into_owned();
        parse_page(&body)
    }
}
