"""
36kr AI channel spike.
Strategy: parse Next.js __NEXT_DATA__ JSON (preferred) or DOM selectors (fallback).
"""
import json
from pathlib import Path

import requests
from bs4 import BeautifulSoup

URL = "https://36kr.com/information/AI"
HEADERS = {
    "User-Agent": (
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 "
        "(KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36"
    ),
    "Accept-Language": "zh-CN,zh;q=0.9,en;q=0.8",
}


def fetch_html() -> str:
    r = requests.get(URL, headers=HEADERS, timeout=15)
    r.raise_for_status()
    return r.text


def try_next_data(html: str) -> list[dict] | None:
    """Try parsing __NEXT_DATA__ script tag (Next.js convention)."""
    soup = BeautifulSoup(html, "lxml")
    tag = soup.find("script", {"id": "__NEXT_DATA__"})
    if not tag or not tag.string:
        return None
    try:
        data = json.loads(tag.string)
    except json.JSONDecodeError:
        return None

    items = _walk_for_articles(data)
    if not items:
        return None

    out: list[dict] = []
    for it in items[:20]:
        # Multiple shapes seen in the wild — try each.
        tm = it.get("templateMaterial") or {}
        title = (
            tm.get("widgetTitle")
            or it.get("title")
            or it.get("widgetTitle")
            or ""
        )
        summary = (tm.get("widgetContent") or it.get("summary") or "")[:300]
        external_id = str(
            it.get("itemId") or it.get("id") or it.get("entityId") or it.get("widgetId") or ""
        )
        out.append({
            "external_id": external_id,
            "title": title,
            "url": _build_url(it, external_id),
            "summary": summary,
            "published_at": it.get("publishTime") or it.get("createdAt"),
        })
    return [o for o in out if o["title"] and o["external_id"]]


def _walk_for_articles(node, depth: int = 0) -> list | None:
    """Recursively look for list of dicts that look like articles."""
    if depth > 10:
        return None
    if isinstance(node, list) and node and isinstance(node[0], dict):
        sample = node[0]
        keys = set(sample.keys())
        # Heuristic: 36kr article objects carry these signature keys.
        if {"itemId", "templateMaterial"} & keys:
            return node
        # Some shapes use `widgetTitle` directly.
        if "widgetTitle" in keys and ("itemId" in keys or "id" in keys):
            return node
    if isinstance(node, dict):
        for v in node.values():
            found = _walk_for_articles(v, depth + 1)
            if found:
                return found
    elif isinstance(node, list):
        for v in node:
            found = _walk_for_articles(v, depth + 1)
            if found:
                return found
    return None


def _build_url(item: dict, external_id: str) -> str:
    if external_id:
        return f"https://36kr.com/p/{external_id}"
    return URL


def try_dom_fallback(html: str) -> list[dict]:
    """Fallback: look for article cards in rendered HTML."""
    soup = BeautifulSoup(html, "lxml")
    items: list[dict] = []
    for selector in [
        "div.information-flow-item",
        "div.article-item",
        "a[href^='/p/']",
    ]:
        cards = soup.select(selector)
        if not cards:
            continue
        for card in cards[:20]:
            title_el = card.select_one("a.article-item-title, h3, .title") or (
                card if card.name == "a" else None
            )
            link_el = card.select_one("a[href^='/p/']") or (
                card if card.name == "a" else None
            )
            if not title_el or not link_el:
                continue
            href = link_el.get("href", "")
            if not href:
                continue
            if not href.startswith("http"):
                href = "https://36kr.com" + href
            external_id = href.rsplit("/", 1)[-1]
            title_text = title_el.get_text(strip=True)
            if not title_text or not external_id:
                continue
            items.append({
                "external_id": external_id,
                "title": title_text,
                "url": href,
                "summary": None,
                "published_at": None,
            })
        if items:
            break
    # Dedup by external_id
    seen = set()
    deduped = []
    for it in items:
        if it["external_id"] in seen:
            continue
        seen.add(it["external_id"])
        deduped.append(it)
    return deduped


def main() -> None:
    html = fetch_html()
    raw_path = Path(__file__).parent / "fixtures" / "kr36_raw.html"
    raw_path.write_text(html, encoding="utf-8")
    print(f"Saved raw HTML: {raw_path} ({len(html)} chars)")

    items = try_next_data(html)
    strategy = "next_data"
    if not items:
        items = try_dom_fallback(html)
        strategy = "dom_fallback"

    if not items:
        print("⚠️  FAILED: Neither __NEXT_DATA__ nor DOM yielded results.")
        print("   Inspect kr36_raw.html manually to find correct selectors.")
        return

    out_path = Path(__file__).parent / "fixtures" / "kr36.json"
    out_path.write_text(
        json.dumps(items, ensure_ascii=False, indent=2),
        encoding="utf-8",
    )
    print(f"Strategy: {strategy}")
    print(f"Fetched {len(items)} items")
    print(f"Wrote: {out_path}")
    for it in items[:5]:
        print(f"  - [{it['external_id']}] {it['title'][:80]}")


if __name__ == "__main__":
    main()
