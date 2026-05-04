"""
AIbase Daily spike.
Strategy: pull /daily index page, extract daily article entries via DOM selectors.
"""
import json
from pathlib import Path
from urllib.parse import urljoin

import requests
from bs4 import BeautifulSoup

INDEX_URL = "https://news.aibase.com/daily"
HEADERS = {
    "User-Agent": (
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 "
        "(KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36"
    ),
    "Accept-Language": "zh-CN,zh;q=0.9,en;q=0.8",
}


def fetch(url: str) -> str:
    r = requests.get(url, headers=HEADERS, timeout=15)
    r.raise_for_status()
    return r.text


def parse_index(html: str) -> tuple[list[dict], str]:
    """Extract daily article list. Returns (items, selector_used)."""
    soup = BeautifulSoup(html, "lxml")
    candidates = [
        "article.post-card",
        "div.article-item",
        "li.list-item",
        "a[href*='/daily/']",
        "a[href*='/news/']",
    ]
    for sel in candidates:
        cards = soup.select(sel)
        if len(cards) < 3:
            continue
        items = _extract_from(cards)
        if items:
            return items, sel
    return [], ""


def _extract_from(cards) -> list[dict]:
    out: list[dict] = []
    seen_ids: set[str] = set()
    for card in cards[:30]:
        link_el = card if card.name == "a" else card.select_one("a[href]")
        if not link_el:
            continue
        href = link_el.get("href") or ""
        if not href or href.startswith("#"):
            continue
        href = urljoin(INDEX_URL, href)
        title_el = (
            card.select_one("h2, h3, .title, .post-title")
            or link_el
        )
        title = title_el.get_text(strip=True)
        if not title or len(title) < 6:
            continue
        time_el = card.select_one("time, .date, .post-date")
        published = time_el.get("datetime") if time_el else None
        # external_id: last non-empty path segment
        external_id = href.rstrip("/").rsplit("/", 1)[-1]
        if not external_id or external_id in seen_ids:
            continue
        seen_ids.add(external_id)
        out.append({
            "external_id": external_id,
            "title": title,
            "url": href,
            "summary": None,
            "published_at": published,
        })
    return out


def main() -> None:
    html = fetch(INDEX_URL)
    raw_path = Path(__file__).parent / "fixtures" / "aibase_raw.html"
    raw_path.write_text(html, encoding="utf-8")
    print(f"Saved raw HTML: {raw_path} ({len(html)} chars)")

    items, sel = parse_index(html)
    if not items:
        print("⚠️  FAILED: no items found with any candidate selector.")
        print("   Open aibase_raw.html in browser, inspect DOM, update selectors.")
        return

    out_path = Path(__file__).parent / "fixtures" / "aibase.json"
    out_path.write_text(
        json.dumps(items, ensure_ascii=False, indent=2),
        encoding="utf-8",
    )
    print(f"Strategy: selector='{sel}'")
    print(f"Fetched {len(items)} entries")
    print(f"Wrote: {out_path}")
    for it in items[:5]:
        print(f"  - [{it['external_id']}] {it['title'][:80]}")


if __name__ == "__main__":
    main()
