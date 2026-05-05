//! Kr36Source tests against the real SSR HTML capture.

use news_widget_app_lib::providers::kr36::parse_page;

#[test]
fn parse_page_extracts_at_least_5_articles() {
    let html = include_str!("fixtures/kr36_page.html");
    let items = parse_page(html).expect("fixture should parse");
    assert!(items.len() >= 5, "got {} items", items.len());
}

#[test]
fn each_item_has_required_fields() {
    let html = include_str!("fixtures/kr36_page.html");
    let items = parse_page(html).expect("parse");
    for (i, it) in items.iter().enumerate() {
        assert!(!it.title.is_empty(), "item {i} title empty");
        assert!(
            it.url.starts_with("https://36kr.com/p/"),
            "item {i} url not a 36kr article: {}",
            it.url
        );
        assert!(!it.external_id.is_empty(), "item {i} external_id empty");
        // List page has no per-item timestamp — must be None per design.
        assert!(
            it.published_at.is_none(),
            "item {i} should not have published_at"
        );
    }
}

#[test]
fn external_id_is_unique_per_item() {
    let html = include_str!("fixtures/kr36_page.html");
    let items = parse_page(html).expect("parse");
    let total = items.len();
    let unique = items
        .iter()
        .map(|it| it.external_id.clone())
        .collect::<std::collections::HashSet<_>>()
        .len();
    assert_eq!(unique, total, "external_id collisions block dedup");
}
