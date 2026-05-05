//! AIbaseSource tests against the real HTML capture.

use news_widget_app_lib::providers::aibase::parse_page;

#[test]
fn parse_page_extracts_at_least_5_dailies() {
    let html = include_str!("fixtures/aibase_page.html");
    let items = parse_page(html).expect("fixture should parse");
    assert!(items.len() >= 5, "got {} items", items.len());
}

#[test]
fn each_item_has_required_fields() {
    let html = include_str!("fixtures/aibase_page.html");
    let items = parse_page(html).expect("parse");
    for (i, it) in items.iter().enumerate() {
        assert!(!it.title.is_empty(), "item {i} title empty");
        assert!(
            it.url.starts_with("http"),
            "item {i} url not http: {}",
            it.url
        );
        assert!(!it.external_id.is_empty(), "item {i} external_id empty");
        // No per-item timestamp on the list page; UI falls back to fetched_at.
        assert!(
            it.published_at.is_none(),
            "item {i} should not have published_at"
        );
    }
}

#[test]
fn external_id_is_unique_per_item() {
    let html = include_str!("fixtures/aibase_page.html");
    let items = parse_page(html).expect("parse");
    let total = items.len();
    let unique: usize = items
        .iter()
        .map(|it| it.external_id.clone())
        .collect::<std::collections::HashSet<_>>()
        .len();
    assert_eq!(unique, total, "duplicate external_id breaks dedup");
}

#[test]
fn primary_selector_yields_daily_urls() {
    // The M0 cheat-sheet primary selector is a[href*='/daily/']; with the
    // current site the items must therefore live under /daily/.
    let html = include_str!("fixtures/aibase_page.html");
    let items = parse_page(html).expect("parse");
    let daily_count = items.iter().filter(|it| it.url.contains("/daily/")).count();
    assert!(
        daily_count >= 5,
        "expected ≥5 /daily/ entries, got {} of {}",
        daily_count,
        items.len()
    );
}
