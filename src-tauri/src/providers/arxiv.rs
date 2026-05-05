//! arXiv cs.AI provider via the official Atom XML API.
//!
//! Strategy (per M0 cheat sheet):
//! - GET <https://export.arxiv.org/api/query?...&max_results=20>
//! - Stream-parse the Atom feed with `quick-xml`, no DOM.
//! - Each `<entry>` becomes a `NewsItem`; the `pdf` link is preferred over
//!   the abstract page so users open the paper directly.
//!
//! Spec ref: §6.4. M0 spike report, §"arXiv".

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use quick_xml::events::Event;
use quick_xml::reader::Reader;

use crate::providers::{NewsItem, ProviderError, SourceProvider};

const API: &str = "http://export.arxiv.org/api/query?search_query=cat:cs.AI&sortBy=submittedDate&sortOrder=descending&max_results=20";

pub struct ArxivSource {
    client: reqwest::Client,
}

impl ArxivSource {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .expect("reqwest client builds with default config"),
        }
    }
}

impl Default for ArxivSource {
    fn default() -> Self {
        Self::new()
    }
}

/// Pure parser. Streams the Atom feed and yields one `NewsItem` per
/// `<entry>`. Tolerant of missing/blank fields — anything that fails to
/// parse a published timestamp is reported as `published_at = None` so
/// the UI's `fetched_at` fallback kicks in.
pub fn parse_atom_feed(xml: &str) -> Result<Vec<NewsItem>, ProviderError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut out: Vec<NewsItem> = Vec::new();
    let mut buf = Vec::new();

    let mut in_entry = false;
    let mut current_tag: Option<String> = None;

    let mut id = String::new();
    let mut title = String::new();
    let mut summary = String::new();
    let mut published = String::new();
    let mut pdf_link = String::new();

    // Helper: extract the pdf href when we see <link title="pdf" href="…"/>.
    fn extract_pdf_link(e: &quick_xml::events::BytesStart, target: &mut String) {
        let mut is_pdf = false;
        let mut href = String::new();
        for attr in e.attributes().flatten() {
            let key = String::from_utf8_lossy(attr.key.as_ref()).to_string();
            let val = attr
                .unescape_value()
                .map(|s| s.to_string())
                .unwrap_or_default();
            if key == "title" && val == "pdf" {
                is_pdf = true;
            }
            if key == "href" {
                href = val;
            }
        }
        if is_pdf && !href.is_empty() {
            *target = href;
        }
    }

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name == "entry" {
                    in_entry = true;
                    id.clear();
                    title.clear();
                    summary.clear();
                    published.clear();
                    pdf_link.clear();
                } else if in_entry {
                    if name == "link" {
                        extract_pdf_link(&e, &mut pdf_link);
                    }
                    current_tag = Some(name);
                }
            }
            Ok(Event::Empty(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if in_entry && name == "link" {
                    extract_pdf_link(&e, &mut pdf_link);
                }
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name == "entry" && in_entry {
                    let external_id = id.rsplit('/').next().unwrap_or(&id).trim().to_string();
                    let published_at = published.parse::<DateTime<Utc>>().ok();
                    let url = if !pdf_link.is_empty() {
                        pdf_link.clone()
                    } else {
                        id.trim().to_string()
                    };
                    let trimmed_title = title.trim().to_string();
                    if !external_id.is_empty() && !trimmed_title.is_empty() && !url.is_empty() {
                        out.push(NewsItem {
                            external_id,
                            title: trimmed_title,
                            url,
                            // arXiv abstracts can run long; cap at 500 chars.
                            summary: Some(summary.trim().chars().take(500).collect()),
                            published_at,
                        });
                    }
                    in_entry = false;
                }
                current_tag = None;
            }
            Ok(Event::Text(t)) => {
                if let Some(tag) = &current_tag {
                    let text = t.unescape().map(|s| s.to_string()).unwrap_or_default();
                    match tag.as_str() {
                        "id" => id.push_str(&text),
                        "title" => title.push_str(&text),
                        "summary" => summary.push_str(&text),
                        "published" => published.push_str(&text),
                        _ => {}
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(ProviderError::Parse(e.to_string())),
            _ => {}
        }
        buf.clear();
    }
    Ok(out)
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
        let body = self.client.get(API).send().await?.text().await?;
        parse_atom_feed(&body)
    }
}
