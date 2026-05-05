//! ArxivSource tests against a real Atom XML capture.

use news_widget_app_lib::providers::arxiv::parse_atom_feed;

#[test]
fn parse_atom_returns_at_least_5_papers() {
    let xml = include_str!("fixtures/arxiv_response.xml");
    let papers = parse_atom_feed(xml).expect("fixture should parse");
    assert!(papers.len() >= 5, "got {} papers", papers.len());
}

#[test]
fn each_entry_has_required_fields() {
    let xml = include_str!("fixtures/arxiv_response.xml");
    let papers = parse_atom_feed(xml).expect("parse");
    for (i, p) in papers.iter().enumerate() {
        assert!(!p.title.is_empty(), "paper {i} has empty title");
        assert!(
            p.url.starts_with("http"),
            "paper {i} url not http: {}",
            p.url
        );
        assert!(!p.external_id.is_empty(), "paper {i} missing external_id");
        assert!(p.summary.is_some(), "paper {i} missing summary");
    }
}

#[test]
fn first_paper_prefers_pdf_link() {
    let xml = include_str!("fixtures/arxiv_response.xml");
    let papers = parse_atom_feed(xml).expect("parse");
    let first = papers.first().expect("at least one paper");
    // The fixture's <link title="pdf" href="…"/> should win over the
    // abstract page <id>.
    assert!(
        first.url.contains("pdf") || first.url.ends_with(".pdf"),
        "expected pdf link, got {}",
        first.url
    );
}

#[test]
fn external_id_is_arxiv_paper_id() {
    let xml = include_str!("fixtures/arxiv_response.xml");
    let papers = parse_atom_feed(xml).expect("parse");
    let first = papers.first().expect("at least one paper");
    // arXiv ids look like 2510.12345 (with optional v1) — definitely no "/"
    // because we split on "/" and took the trailing slug.
    assert!(
        !first.external_id.contains('/'),
        "got {}",
        first.external_id
    );
    assert!(
        first.external_id.len() >= 5,
        "id too short: {}",
        first.external_id
    );
}
