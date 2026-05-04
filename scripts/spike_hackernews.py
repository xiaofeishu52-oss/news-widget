"""
HackerNews spike: pull top stories, filter for AI keywords, output up to 10 items.
Source of truth: https://hacker-news.firebaseio.com/v0/topstories.json
"""
import json
import re
import time
from pathlib import Path

import requests

AI_PATTERN = re.compile(
    r"\b(AI|LLM|GPT|Claude|Gemini|OpenAI|Anthropic|DeepSeek|Llama|Mistral|"
    r"transformer|neural network|machine learning|artificial intelligence)\b",
    re.IGNORECASE,
)
TOP_URL = "https://hacker-news.firebaseio.com/v0/topstories.json"
ITEM_URL = "https://hacker-news.firebaseio.com/v0/item/{}.json"


def fetch_top_ids(limit: int = 100) -> list[int]:
    r = requests.get(TOP_URL, timeout=10)
    r.raise_for_status()
    return r.json()[:limit]


def fetch_item(item_id: int) -> dict | None:
    r = requests.get(ITEM_URL.format(item_id), timeout=10)
    r.raise_for_status()
    return r.json()


def main() -> None:
    ids = fetch_top_ids()
    print(f"Top story ids fetched: {len(ids)}")
    matched: list[dict] = []
    scanned = 0
    for i, item_id in enumerate(ids):
        if len(matched) >= 10:
            break
        item = fetch_item(item_id)
        scanned += 1
        if not item or item.get("type") != "story":
            continue
        title = item.get("title", "")
        if AI_PATTERN.search(title):
            matched.append({
                "external_id": str(item_id),
                "title": title,
                "url": item.get("url", f"https://news.ycombinator.com/item?id={item_id}"),
                "summary": None,
                "published_at": item.get("time"),
            })
        if i % 10 == 0:
            time.sleep(0.2)  # be polite

    out_path = Path(__file__).parent / "fixtures" / "hackernews.json"
    out_path.write_text(
        json.dumps(matched, ensure_ascii=False, indent=2),
        encoding="utf-8",
    )

    print(f"Scanned {scanned} stories, matched {len(matched)} AI-related items")
    print(f"Wrote: {out_path}")
    for m in matched[:5]:
        print(f"  - [{m['external_id']}] {m['title']}")


if __name__ == "__main__":
    main()
