//! AiBotCnSource tests against the real HTML capture (UTF-8 decoded
//! via the spike script before commit, so include_str! sees clean text).

use news_widget_app_lib::providers::aibotcn::{make_external_id, parse_page};

#[test]
fn parse_page_extracts_at_least_10_news() {
    let html = include_str!("fixtures/aibotcn_page.html");
    let items = parse_page(html).expect("fixture should parse");
    assert!(items.len() >= 10, "got {} items", items.len());
}

#[test]
fn each_item_has_required_fields() {
    let html = include_str!("fixtures/aibotcn_page.html");
    let items = parse_page(html).expect("parse");
    for (i, it) in items.iter().enumerate() {
        assert!(!it.title.is_empty(), "item {i} title empty");
        assert!(
            it.url.starts_with("http"),
            "item {i} url not http: {}",
            it.url
        );
        assert_eq!(it.external_id.len(), 16, "external_id must be 16 hex chars");
        assert!(
            it.external_id.chars().all(|c| c.is_ascii_hexdigit()),
            "external_id not hex: {}",
            it.external_id
        );
        assert!(it.published_at.is_none(), "no per-item timestamp expected");
    }
}

#[test]
fn make_external_id_is_stable() {
    // sha1(title|url) must be deterministic — the scheduler relies on it
    // for INSERT-OR-IGNORE dedup across refreshes.
    let id1 = make_external_id("xAI 推出最新旗舰推理模型 Grok 4.3", "https://example.com/a");
    let id2 = make_external_id("xAI 推出最新旗舰推理模型 Grok 4.3", "https://example.com/a");
    assert_eq!(id1, id2);
    assert_eq!(id1.len(), 16);
    let id3 = make_external_id("different title", "https://example.com/a");
    assert_ne!(id1, id3, "different titles must produce different ids");
}

#[test]
fn parser_finds_chinese_titles_intact() {
    // Sanity check: the fixture contains at least one Chinese-character
    // title. This guards against regressions in the UTF-8 path even
    // though the parser itself is encoding-agnostic.
    let html = include_str!("fixtures/aibotcn_page.html");
    let items = parse_page(html).expect("parse");
    let any_chinese = items.iter().any(|it| {
        it.title
            .chars()
            .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
    });
    assert!(
        any_chinese,
        "no Chinese-character title found — encoding regression?"
    );
}

#[test]
fn no_duplicate_external_ids_within_one_fetch() {
    let html = include_str!("fixtures/aibotcn_page.html");
    let items = parse_page(html).expect("parse");
    let total = items.len();
    let unique = items
        .iter()
        .map(|it| it.external_id.clone())
        .collect::<std::collections::HashSet<_>>()
        .len();
    assert_eq!(unique, total, "duplicate external_ids would block dedup");
}
