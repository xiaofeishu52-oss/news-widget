//! 36Kr AI channel provider.
//!
//! Strategy (per M0 cheat sheet — `__NEXT_DATA__` was attempted in the
//! spike and rejected because the JSON shape on the live site no longer
//! matches the documented one). DOM is the canonical path:
//!
//! - Cards live under `div.information-flow-item`.
//! - Each card carries an inner anchor `a[href^='/p/']`.
//! - Title text comes from `a.article-item-title, h3, .title`.
//!
//! Spec ref: §6.4. M0 spike report, §"36氪".

use async_trait::async_trait;
use scraper::{Html, Selector};

use crate::providers::{NewsItem, ProviderError, SourceProvider};

const URL: &str = "https://36kr.com/information/AI";
const URL_PREFIX: &str = "https://36kr.com";
const UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";
const ITEM_CAP: usize = 20;

pub struct Kr36Source {
    client: reqwest::Client,
}

impl Kr36Source {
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

impl Default for Kr36Source {
    fn default() -> Self {
        Self::new()
    }
}

/// Pure parser. Walks the SSR HTML for `div.information-flow-item` cards
/// and pulls (external_id, title, url) from each. Fails closed when fewer
/// than 3 cards are visible — that indicates a layout change rather than
/// an empty channel, and the scheduler should surface it as an error.
pub fn parse_page(html: &str) -> Result<Vec<NewsItem>, ProviderError> {
    let doc = Html::parse_document(html);

    // Selectors are static — `unwrap` is fine because failure here is a
    // programmer error, not runtime data.
    let card_sel = Selector::parse("div.information-flow-item")
        .map_err(|e| ProviderError::Parse(format!("kr36 card selector: {e:?}")))?;
    let link_sel = Selector::parse("a[href^='/p/']")
        .map_err(|e| ProviderError::Parse(format!("kr36 link selector: {e:?}")))?;
    let title_sel = Selector::parse("a.article-item-title, h3, .title")
        .map_err(|e| ProviderError::Parse(format!("kr36 title selector: {e:?}")))?;

    let cards: Vec<_> = doc.select(&card_sel).collect();
    if cards.len() < 3 {
        return Err(ProviderError::Parse(format!(
            "kr36: only {} cards found (layout change?)",
            cards.len()
        )));
    }

    let mut out: Vec<NewsItem> = Vec::with_capacity(ITEM_CAP);
    for card in cards.into_iter().take(ITEM_CAP) {
        let Some(link_el) = card.select(&link_sel).next() else {
            continue;
        };
        let href = link_el.value().attr("href").unwrap_or("");
        if href.is_empty() {
            continue;
        }
        let url = if href.starts_with("http") {
            href.to_string()
        } else {
            format!("{URL_PREFIX}{href}")
        };
        // External id = trailing slug after the final '/'.
        let external_id = url
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_string();
        if external_id.is_empty() {
            continue;
        }

        // Title prefers an inner heading; falls back to the link text.
        let title = card
            .select(&title_sel)
            .next()
            .map(|e| e.text().collect::<String>())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| link_el.text().collect::<String>());
        let title = title.trim().to_string();
        if title.is_empty() {
            continue;
        }

        out.push(NewsItem {
            external_id,
            title,
            url,
            summary: None,
            // The list page does NOT carry a per-item timestamp — leave
            // None so `fetched_at` drives ordering.
            published_at: None,
        });
    }
    Ok(out)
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
        let body = self.client.get(URL).send().await?.text().await?;
        parse_page(&body)
    }
}
