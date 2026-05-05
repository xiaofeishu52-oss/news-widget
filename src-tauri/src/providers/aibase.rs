//! AIbase Daily provider.
//!
//! Strategy (per M0 cheat sheet):
//! - The site is now an English-localised "AI Daily" digest. Each entry on
//!   the index is one daily roll-up article; for MVP we treat the daily
//!   itself as one news item and don't split sub-headlines.
//! - Primary selector: `a[href*='/daily/']` (anchor-based, robust).
//! - Fallback selectors handle layout drift.
//!
//! Spec ref: §6.4. M0 spike report, §"AIbase".

use async_trait::async_trait;
use scraper::{ElementRef, Html, Selector};

use crate::providers::{NewsItem, ProviderError, SourceProvider};

const URL: &str = "https://news.aibase.com/daily";
const URL_PREFIX: &str = "https://news.aibase.com";
const UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/120.0";
const ITEM_CAP: usize = 20;

/// Selector candidates, ordered by M0 confidence: the anchor-based one is
/// the primary because it survives wrapper-class renames.
const CANDIDATES: &[&str] = &[
    "a[href*='/daily/']",
    "article.post-card",
    "div.article-item",
    "li.list-item",
    "a[href*='/news/']",
];

pub struct AIbaseSource {
    client: reqwest::Client,
}

impl AIbaseSource {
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

impl Default for AIbaseSource {
    fn default() -> Self {
        Self::new()
    }
}

/// Pure parser. Tries each candidate selector in order; the first one that
/// yields ≥ 3 items wins.
pub fn parse_page(html: &str) -> Result<Vec<NewsItem>, ProviderError> {
    let doc = Html::parse_document(html);
    let title_sel = Selector::parse("h2, h3, .title, .post-title")
        .map_err(|e| ProviderError::Parse(format!("aibase title selector: {e:?}")))?;
    let link_sel = Selector::parse("a")
        .map_err(|e| ProviderError::Parse(format!("aibase link selector: {e:?}")))?;

    for css in CANDIDATES {
        let Ok(sel) = Selector::parse(css) else {
            continue;
        };
        let nodes: Vec<ElementRef> = doc.select(&sel).collect();
        if nodes.len() < 3 {
            continue;
        }

        let mut out: Vec<NewsItem> = Vec::with_capacity(ITEM_CAP);
        let mut seen = std::collections::HashSet::<String>::new();

        for node in nodes.into_iter() {
            if out.len() >= ITEM_CAP {
                break;
            }

            // Resolve the anchor: either the node itself if it's an <a>,
            // or the first inner <a>.
            let link_node = if node.value().name() == "a" {
                Some(node)
            } else {
                node.select(&link_sel).next()
            };
            let Some(link_node) = link_node else { continue };

            let href = link_node.value().attr("href").unwrap_or("");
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

            // External id = trailing slug of the URL path.
            let external_id = url
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or("")
                .to_string();
            if external_id.is_empty() || !seen.insert(external_id.clone()) {
                continue;
            }

            // Title: prefer an inner heading, fall back to anchor text.
            let title = node
                .select(&title_sel)
                .next()
                .map(|e| e.text().collect::<String>())
                .filter(|s| s.trim().chars().count() >= 6)
                .unwrap_or_else(|| link_node.text().collect::<String>());
            let title = title.trim().to_string();
            if title.chars().count() < 6 {
                continue;
            }

            out.push(NewsItem {
                external_id,
                title,
                url,
                summary: None,
                // List page has no per-item timestamp.
                published_at: None,
            });
        }

        if !out.is_empty() {
            return Ok(out);
        }
    }
    Err(ProviderError::Parse(
        "aibase: no items matched any selector candidate".into(),
    ))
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
        let body = self.client.get(URL).send().await?.text().await?;
        parse_page(&body)
    }
}
