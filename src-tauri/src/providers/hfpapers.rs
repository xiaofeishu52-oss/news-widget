//! HuggingFace Daily Papers provider.
//!
//! HF's daily curation page (https://huggingface.co/papers) is server-
//! rendered with a hydration anchor: a `<div data-target="DailyPapers"
//! data-props="…JSON…">` element carrying the entire feed as a single
//! JSON blob. Parsing that blob is dramatically more reliable than DOM
//! scraping, and gives us fields the arXiv RSS does not — most notably
//! `upvotes` (community signal) and `ai_summary` (HF-generated 1-2
//! sentence summary).
//!
//! Output contract:
//! - external_id  ← `paper.id` (arXiv id, e.g. `"2604.27660"`)
//! - title        ← `paper.title`
//! - url          ← `https://huggingface.co/papers/{id}` (HF page so
//!   user lands on the discussion + linked code, not a raw PDF)
//! - summary      ← `"⬆ {upvotes} · {ai_summary}"` when both present;
//!   falls back to the truncated arXiv abstract
//! - published_at ← `paper.publishedAt` parsed as RFC-3339
//!
//! Spec ref: v0.2.0 source addition.

use async_trait::async_trait;
use scraper::{Html, Selector};
use serde::Deserialize;

use crate::providers::{NewsItem, ProviderError, SourceProvider};

const URL: &str = "https://huggingface.co/papers";
const PAPER_URL_PREFIX: &str = "https://huggingface.co/papers/";
const UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";
/// Daily curation tops out at ~12 papers; cap defensively in case HF
/// ever paginates a much larger backlog into the same anchor.
const ITEM_CAP: usize = 30;
/// Trim raw arXiv abstracts to keep card layout stable when ai_summary
/// is missing for a given paper.
const SUMMARY_MAX_CHARS: usize = 280;

pub struct HfPapersSource {
    client: reqwest::Client,
}

impl HfPapersSource {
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

impl Default for HfPapersSource {
    fn default() -> Self {
        Self::new()
    }
}

// --- JSON schema (subset we care about) -------------------------------

#[derive(Debug, Deserialize)]
struct DailyProps {
    #[serde(rename = "dailyPapers", default)]
    daily_papers: Vec<DailyEntry>,
}

#[derive(Debug, Deserialize)]
struct DailyEntry {
    paper: PaperInner,
}

#[derive(Debug, Deserialize)]
struct PaperInner {
    id: String,
    title: String,
    #[serde(default)]
    summary: String,
    #[serde(rename = "ai_summary", default)]
    ai_summary: Option<String>,
    #[serde(default)]
    upvotes: Option<i64>,
    #[serde(rename = "publishedAt", default)]
    published_at: Option<String>,
}

// --- Pure parser ------------------------------------------------------

/// Pure parser. Locates the hydration anchor, deserialises its
/// `data-props` JSON, and projects each paper into a `NewsItem`.
/// Fails closed when the anchor is absent or the array is empty so the
/// scheduler surfaces it as a fetch error rather than silently
/// emptying the feed.
pub fn parse_page(html: &str) -> Result<Vec<NewsItem>, ProviderError> {
    let doc = Html::parse_document(html);
    let sel = Selector::parse(r#"[data-target="DailyPapers"]"#)
        .map_err(|e| ProviderError::Parse(format!("hfpapers selector: {e:?}")))?;

    let el = doc.select(&sel).next().ok_or_else(|| {
        ProviderError::Parse("hfpapers: data-target=DailyPapers element not found".into())
    })?;
    let raw = el
        .value()
        .attr("data-props")
        .ok_or_else(|| ProviderError::Parse("hfpapers: data-props attribute missing".into()))?;

    // `scraper` already HTML-unescapes attribute values, so the raw
    // bytes here are the literal JSON.
    let props: DailyProps = serde_json::from_str(raw)
        .map_err(|e| ProviderError::Parse(format!("hfpapers data-props json: {e}")))?;

    if props.daily_papers.is_empty() {
        return Err(ProviderError::Parse(
            "hfpapers: dailyPapers array empty (off-day or layout change?)".into(),
        ));
    }

    let mut out: Vec<NewsItem> = Vec::with_capacity(props.daily_papers.len().min(ITEM_CAP));
    for entry in props.daily_papers.into_iter().take(ITEM_CAP) {
        let p = entry.paper;
        let id = p.id.trim();
        if id.is_empty() {
            continue;
        }
        let title = p.title.trim().to_string();
        if title.is_empty() {
            continue;
        }

        // Prefer the AI-generated short summary; fall back to a
        // truncated arXiv abstract so cards stay roughly the same
        // height in the list.
        let body = p
            .ai_summary
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| truncate_chars(p.summary.trim(), SUMMARY_MAX_CHARS));

        let summary = match p.upvotes {
            Some(n) if n > 0 => format!("⬆ {n} · {body}"),
            _ => body,
        };

        let published_at = p
            .published_at
            .as_deref()
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.with_timezone(&chrono::Utc));

        out.push(NewsItem {
            external_id: id.to_string(),
            title,
            url: format!("{PAPER_URL_PREFIX}{id}"),
            summary: Some(summary),
            published_at,
        });
    }
    Ok(out)
}

/// Truncate to `max_chars` *Unicode scalar values*, not bytes — abstracts
/// often contain CJK characters and a byte-based cut would corrupt them.
fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let truncated: String = s.chars().take(max_chars).collect();
    format!("{}…", truncated.trim_end())
}

#[async_trait]
impl SourceProvider for HfPapersSource {
    fn id(&self) -> &'static str {
        "hfpapers"
    }
    fn display_name(&self) -> &'static str {
        "HF Papers"
    }

    async fn fetch(&self, _config: &serde_json::Value) -> Result<Vec<NewsItem>, ProviderError> {
        let body = self.client.get(URL).send().await?.text().await?;
        parse_page(&body)
    }
}
