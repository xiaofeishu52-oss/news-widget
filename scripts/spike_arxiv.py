"""
arXiv spike: pull latest cs.AI papers via Atom API.
Source of truth: http://export.arxiv.org/api/query
"""
import json
from pathlib import Path
from xml.etree import ElementTree as ET

import requests

API = "http://export.arxiv.org/api/query"
NS = {
    "atom": "http://www.w3.org/2005/Atom",
    "arxiv": "http://arxiv.org/schemas/atom",
}


def fetch_papers(max_results: int = 20) -> tuple[list[dict], str]:
    params = {
        "search_query": "cat:cs.AI",
        "sortBy": "submittedDate",
        "sortOrder": "descending",
        "max_results": max_results,
    }
    r = requests.get(API, params=params, timeout=15)
    r.raise_for_status()
    raw_xml = r.text

    root = ET.fromstring(raw_xml)
    out: list[dict] = []
    for entry in root.findall("atom:entry", NS):
        arxiv_id_url = entry.findtext("atom:id", default="", namespaces=NS)
        external_id = arxiv_id_url.rsplit("/", 1)[-1]  # e.g. "2511.12345v1"
        title = (entry.findtext("atom:title", default="", namespaces=NS) or "").strip()
        summary = (entry.findtext("atom:summary", default="", namespaces=NS) or "").strip()
        published = entry.findtext("atom:published", default="", namespaces=NS)
        pdf_link = ""
        for link in entry.findall("atom:link", NS):
            if link.attrib.get("title") == "pdf":
                pdf_link = link.attrib.get("href", "")
                break
        out.append({
            "external_id": external_id,
            "title": " ".join(title.split()),  # collapse whitespace
            "url": pdf_link or arxiv_id_url,
            "summary": " ".join(summary.split())[:500],
            "published_at": published,
        })
    return out, raw_xml


def main() -> None:
    papers, raw_xml = fetch_papers()

    fixtures_dir = Path(__file__).parent / "fixtures"
    out_json = fixtures_dir / "arxiv.json"
    out_xml = fixtures_dir / "arxiv_raw.xml"
    out_json.write_text(
        json.dumps(papers, ensure_ascii=False, indent=2),
        encoding="utf-8",
    )
    out_xml.write_text(raw_xml, encoding="utf-8")

    print(f"Fetched {len(papers)} arXiv cs.AI papers")
    print(f"Wrote: {out_json}")
    print(f"Wrote: {out_xml} (for M2 unit-test fixture)")
    for p in papers[:3]:
        print(f"  - [{p['external_id']}] {p['title'][:80]}")


if __name__ == "__main__":
    main()
