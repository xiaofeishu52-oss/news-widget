//! HfPapersSource tests against the real SSR HTML capture from
//! 2026-05-05 (12 papers).

use news_widget_app_lib::providers::hfpapers::parse_page;

#[test]
fn parse_page_extracts_at_least_5_papers() {
    let html = include_str!("fixtures/hfpapers_2026-05-05.html");
    let items = parse_page(html).expect("fixture should parse");
    assert!(items.len() >= 5, "got {} items", items.len());
}

#[test]
fn each_item_has_required_fields() {
    let html = include_str!("fixtures/hfpapers_2026-05-05.html");
    let items = parse_page(html).expect("parse");
    for (i, it) in items.iter().enumerate() {
        assert!(!it.title.is_empty(), "item {i} title empty");
        assert!(
            it.url.starts_with("https://huggingface.co/papers/"),
            "item {i} url wrong: {}",
            it.url
        );
        assert!(!it.external_id.is_empty(), "item {i} external_id empty");
        let s = it.summary.as_ref().expect("summary required");
        assert!(!s.is_empty(), "item {i} summary empty");
    }
}

#[test]
fn upvote_prefix_appears_for_popular_papers() {
    // The first paper in the spike capture had 43 upvotes; at least
    // one item must therefore carry the "⬆ N · " prefix. This guards
    // against silently dropping the upvote field if HF renames it.
    let html = include_str!("fixtures/hfpapers_2026-05-05.html");
    let items = parse_page(html).expect("parse");
    let any_with_upvote = items.iter().any(|it| {
        it.summary
            .as_deref()
            .map(|s| s.starts_with("⬆ "))
            .unwrap_or(false)
    });
    assert!(any_with_upvote, "expected at least one ⬆-prefixed summary");
}

#[test]
fn external_id_is_arxiv_paper_id() {
    let html = include_str!("fixtures/hfpapers_2026-05-05.html");
    let items = parse_page(html).expect("parse");
    let first = items.first().expect("at least one");
    // arXiv-style id: digits + a single period (e.g. "2604.27660").
    // Versioned ids like 2604.27660v2 are also accepted (digits + 'v').
    assert!(
        first
            .external_id
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == 'v'),
        "id has unexpected chars: {}",
        first.external_id
    );
}

#[test]
fn external_ids_unique_within_one_fetch() {
    let html = include_str!("fixtures/hfpapers_2026-05-05.html");
    let items = parse_page(html).expect("parse");
    let total = items.len();
    let unique = items
        .iter()
        .map(|i| i.external_id.clone())
        .collect::<std::collections::HashSet<_>>()
        .len();
    assert_eq!(total, unique, "duplicate external_ids in feed");
}

#[test]
fn published_at_is_populated_when_present() {
    // HF's daily props always carry publishedAt for arXiv-sourced
    // entries; treat ≥80% coverage as the contract so a single
    // missing-timestamp paper doesn't fail this assertion.
    let html = include_str!("fixtures/hfpapers_2026-05-05.html");
    let items = parse_page(html).expect("parse");
    let with_date = items.iter().filter(|i| i.published_at.is_some()).count();
    assert!(
        with_date * 5 >= items.len() * 4,
        "only {with_date}/{} items have published_at",
        items.len()
    );
}
