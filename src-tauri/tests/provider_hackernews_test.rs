//! HackerNews provider tests using local fixtures.
//!
//! Strategy: keep `parse_item` / `filter_ai_titles` as pure functions so
//! we can exercise them deterministically without touching the network.

use news_widget_app_lib::providers::hackernews::{filter_ai_titles, parse_item};

#[test]
fn parse_item_extracts_title_url_id_and_published() {
    let json = include_str!("fixtures/hackernews_item_sample.json");
    let item = parse_item(json).expect("fixture should parse cleanly");
    assert!(!item.title.is_empty(), "title must be non-empty");
    assert!(
        item.url.starts_with("http"),
        "url must be http(s): {}",
        item.url
    );
    assert!(
        !item.external_id.is_empty(),
        "external_id required for dedup"
    );
    assert!(
        item.published_at.is_some(),
        "HN exposes per-item time; fixture should yield Some"
    );
}

#[test]
fn parse_item_rejects_non_story_types() {
    // Minimal hand-crafted JSON: type=comment must be rejected.
    let json = r#"{"id":1,"type":"comment","by":"x","text":"hi","time":1700000000}"#;
    let err = parse_item(json).expect_err("comment must be rejected");
    let msg = err.to_string();
    assert!(msg.contains("not a story"), "unexpected error: {msg}");
}

#[test]
fn parse_item_synthesizes_permalink_when_url_missing() {
    // Ask HN posts have no `url` — we should fall back to the HN permalink.
    let json = r#"{"id":42,"type":"story","title":"Ask HN: anything?","time":1700000000}"#;
    let item = parse_item(json).expect("Ask HN must parse");
    assert_eq!(item.url, "https://news.ycombinator.com/item?id=42");
}

#[test]
fn filter_ai_titles_keeps_only_relevant_indices() {
    let titles = [
        "OpenAI releases new GPT",   // 0  match (OpenAI, GPT)
        "How to train your puppy",   // 1  no
        "Anthropic Claude can code", // 2  match (Anthropic, Claude)
        "10 cooking tips",           // 3  no
        "DeepSeek beats benchmark",  // 4  match (DeepSeek)
    ];
    let kept = filter_ai_titles(titles.iter().copied());
    assert_eq!(kept, vec![0, 2, 4]);
}

#[test]
fn filter_ai_titles_respects_word_boundary() {
    // Substrings containing "ai" must NOT match the bare AI keyword.
    let titles = [
        "aircraft engineering",
        "ailment of the week",
        "the aim is high",
    ];
    let kept = filter_ai_titles(titles.iter().copied());
    assert!(
        kept.is_empty(),
        "word-boundary regex must reject substrings: {kept:?}"
    );
}
