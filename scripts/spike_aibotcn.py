"""
ai-bot.cn daily AI news spike.

Strategy:
1. Try WordPress RSS endpoints first (preferred). As of 2026-05, all RSS
   endpoints return a 239-char HTML stub (RSS appears disabled), so HTML
   parsing is the de-facto path.
2. HTML scraping: the /daily-ai-news/ page is a single long aggregated
   article. Each individual news headline is an <h2> inside
   <div class="news-content">, with an embedded <a> linking to the source
   article (mp.weixin.qq.com / ithome.com / ai-bot.cn / etc.).

Encoding note: ai-bot.cn responses lack a charset header, so requests
defaults to ISO-8859-1. We force UTF-8 explicitly.
"""
import hashlib
import json
from pathlib import Path
from urllib.parse import urljoin

import feedparser
import requests
from bs4 import BeautifulSoup

INDEX_URL = "https://ai-bot.cn/daily-ai-news/"
RSS_CANDIDATES = [
    "https://ai-bot.cn/feed/",
    "https://ai-bot.cn/daily-ai-news/feed/",
    "https://ai-bot.cn/?feed=rss2",
]
HEADERS = {
    "User-Agent": (
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 "
        "(KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36"
    ),
}


def try_rss() -> tuple[list[dict] | None, str | None, bytes | None]:
    """Returns (items, working_url, raw_bytes) or (None, None, None) on failure."""
    for url in RSS_CANDIDATES:
        try:
            r = requests.get(url, headers=HEADERS, timeout=10)
            if r.status_code != 200:
                print(f"  RSS {url} → HTTP {r.status_code}")
                continue
            text = r.text
            if ("<rss" not in text) and ("<feed" not in text):
                print(f"  RSS {url} → response is not feed (got {len(text)} chars of HTML)")
                continue
            feed = feedparser.parse(r.content)
            entries = feed.entries
            if not entries:
                print(f"  RSS {url} → parsed but 0 entries")
                continue
            print(f"  ✓ RSS works: {url} ({len(entries)} entries)")
            out: list[dict] = []
            for e in entries[:20]:
                out.append({
                    "external_id": e.get("id") or e.get("link") or "",
                    "title": e.get("title", ""),
                    "url": e.get("link", ""),
                    "summary": (e.get("summary") or "")[:300],
                    "published_at": e.get("published"),
                })
            return out, url, r.content
        except requests.RequestException as exc:
            print(f"  RSS {url} → exception: {exc}")
            continue
    return None, None, None


def try_html() -> list[dict]:
    r = requests.get(INDEX_URL, headers=HEADERS, timeout=15)
    r.raise_for_status()
    # ai-bot.cn does not send charset in headers; force UTF-8.
    html = r.content.decode("utf-8", errors="replace")
    raw_path = Path(__file__).parent / "fixtures" / "aibotcn_raw.html"
    raw_path.write_text(html, encoding="utf-8")
    print(f"  Saved raw HTML: {raw_path} ({len(html)} chars)")

    soup = BeautifulSoup(html, "lxml")
    # Each news headline is an <h2> inside div.news-content.
    headings = soup.select("div.news-content h2")
    print(f"  Found {len(headings)} <h2> nodes inside div.news-content")

    items: list[dict] = []
    seen: set[str] = set()
    for h2 in headings[:50]:
        title = h2.get_text(strip=True)
        if not title or len(title) < 4:
            continue
        link = h2.find("a")
        if link and link.get("href"):
            href = urljoin(INDEX_URL, link["href"])
        else:
            # Some headlines may lack an outbound link (rare); fall back to
            # the digest article URL with a fragment derived from the title.
            href = INDEX_URL
        # external_id: stable hash of (title + href) — items don't carry
        # numeric IDs and href domains vary (mp.weixin / ithome / etc.).
        external_id = hashlib.sha1(
            (title + "|" + href).encode("utf-8")
        ).hexdigest()[:16]
        if external_id in seen:
            continue
        seen.add(external_id)
        items.append({
            "external_id": external_id,
            "title": title,
            "url": href,
            "summary": None,
            "published_at": None,
        })
    return items


def main() -> None:
    print("Trying RSS endpoints...")
    items, working_rss_url, raw_rss = try_rss()
    strategy = "rss"
    if items:
        # Save the raw RSS for M2 fixture
        raw_path = Path(__file__).parent / "fixtures" / "aibotcn_feed.xml"
        raw_path.write_bytes(raw_rss or b"")
        print(f"  Saved raw RSS: {raw_path}")
    else:
        print("RSS failed, falling back to HTML...")
        items = try_html()
        strategy = "html"

    if not items:
        print("⚠️  FAILED: ai-bot.cn unreachable via both RSS and HTML")
        return

    out_path = Path(__file__).parent / "fixtures" / "aibotcn.json"
    out_path.write_text(
        json.dumps(items, ensure_ascii=False, indent=2),
        encoding="utf-8",
    )
    print(f"\nStrategy: {strategy}" + (f" (url: {working_rss_url})" if working_rss_url else ""))
    print(f"Fetched {len(items)} items")
    print(f"Wrote: {out_path}")
    for it in items[:5]:
        print(f"  - [{(it['external_id'] or '')[:40]}] {it['title'][:80]}")


if __name__ == "__main__":
    main()
