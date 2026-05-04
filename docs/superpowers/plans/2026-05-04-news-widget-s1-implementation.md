# AI News Desktop Widget (S1 · MVP) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 在 macOS 桌面部件层常驻一个聚合 5 个 AI 新闻源的 Tauri 小窗，作为 S1 MVP 交付。

**Architecture:** Tauri (Rust + React/TS) + SQLite + framer-motion。Rust 侧定义 `SourceProvider` trait，MVP 阶段只实现 `HttpProvider`（5 个源），为 S2/S3 预留 `OpencliProvider` 扩展点。视觉走 immersive 深空风格。

**Tech Stack:** Tauri 2 · Rust · React 19 · TypeScript 5 · Vite 6 · Tailwind 3 · shadcn/ui · framer-motion 11 · zustand · rusqlite · tokio · reqwest · scraper · quick-xml · objc2

**Spec:** `docs/superpowers/specs/2026-05-04-news-widget-s1-design.md`

---

## 文件结构总览

实施过程中要创建/修改的文件（精简列表，详细路径在 task 内）：

```
news-widget/
├─ scripts/spike_*.py                     # M0 抓取可行性验证（验证后保留作文档）
├─ scripts/fixtures/*.{html,json,xml}    # 各源响应快照，供后续单测使用
│
├─ src-tauri/
│  ├─ Cargo.toml
│  ├─ tauri.conf.json
│  ├─ build.rs
│  ├─ icons/                             # M6 生成
│  └─ src/
│     ├─ main.rs                         # M1: Tauri setup + window init
│     ├─ commands.rs                     # M2-M5: IPC 处理函数
│     ├─ macos_window.rs                 # M1: NSWindow 桥接
│     ├─ db/{mod.rs, schema.rs, queries.rs}   # M1: SQLite DAO
│     ├─ providers/{mod.rs, hackernews.rs, arxiv.rs, kr36.rs, aibase.rs, aibotcn.rs}
│     ├─ scheduler.rs                    # M2: 定时调度 + 退避
│     └─ logging.rs                      # M5: tracing 配置
│
├─ src/                                  # 前端
│  ├─ main.tsx
│  ├─ App.tsx
│  ├─ index.css
│  ├─ store.ts                           # Zustand
│  ├─ lib/{tauri.ts, format.ts}
│  ├─ hooks/{useNews.ts, useEvents.ts}
│  └─ components/
│     ├─ WindowFrame.tsx
│     ├─ TitleBar.tsx
│     ├─ RefreshButton.tsx
│     ├─ SourceTabs.tsx
│     ├─ NewsList.tsx
│     ├─ NewsCard.tsx
│     ├─ StatusBar.tsx
│     └─ SettingsPanel.tsx
│
├─ package.json, tsconfig.json, vite.config.ts, tailwind.config.js, postcss.config.js
├─ .github/workflows/{ci.yml, release.yml}    # M6
└─ README.md                                  # M6
```

---

## 里程碑总览

| M | 内容 | 目标产出 |
|---|---|---|
| **M0** | 抓取可行性 spike | 5 个源都能拿到数据，HTML/JSON fixture 落盘 |
| **M1** | Tauri 壳 + NSWindow + SQLite | 空窗口出现在桌面部件层，DB 建好 |
| **M2** | 5 个 Provider + Scheduler | `cargo test` 全绿，DB 自动填充 |
| **M3** | 前端列表 + 刷新 + 基本样式 | 能看到新闻流，点击打开浏览器 |
| **M4** | 动画 + 设置面板 + 状态栏 | 视觉完整，动效流畅 |
| **M5** | 错误处理 + 日志 + 容错 | 单源失败不影响其他，日志可读 |
| **M6** | `.dmg` + CI + README | 另一台 Mac 能装上跑 |

---

# M0 · 抓取可行性 Spike

**目标**：用 Python 脚本探测 5 个数据源，确认每个源都能拿到至少 5 条结构化新闻数据。**这一步走 Python 是因为快**——我们要的是探测出可行的 URL/选择器/解析路径，把结果固化为 fixture 文件供 M2 的 Rust 实现做单测。Spike 不进生产代码。

**为什么必须做**：spec 第 6.4 节明确标注 36氪/AIbase/ai-bot.cn 三个 HTML 源需要"实施前 spike 验证"。如果某个源根本抓不到，需要替换源（例如改为 Feedly RSS）或调整 spec。

**预计耗时**：1.5-3 小时（取决于网站反爬强度）

---

### Task 0.1: Scaffold spike 目录 + 探测 HackerNews + arXiv

**Files:**
- Create: `scripts/spike_hackernews.py`
- Create: `scripts/spike_arxiv.py`
- Create: `scripts/fixtures/.gitkeep`
- Create: `scripts/requirements.txt`
- Create: `scripts/README.md`

**Why these two first:** HN 和 arXiv 是公开 JSON/Atom API，预期一定能成。先跑通这两个建立基础设施信心，再处理风险更高的 3 个 HTML 源。

- [ ] **Step 1: 创建脚本目录和依赖文件**

```bash
mkdir -p scripts/fixtures
touch scripts/fixtures/.gitkeep
```

写 `scripts/requirements.txt`：

```
requests>=2.31.0
beautifulsoup4>=4.12.0
lxml>=5.0.0
feedparser>=6.0.10
```

写 `scripts/README.md`：

```markdown
# Spike Scripts

These Python scripts probe each news source to verify it's reachable and parseable.
The output JSON files in `fixtures/` are committed and used by Rust unit tests in M2.

## Setup
```bash
cd scripts
python3 -m venv .venv
source .venv/bin/activate
pip install -r requirements.txt
```

## Run
```bash
python spike_hackernews.py
python spike_arxiv.py
python spike_kr36.py
python spike_aibase.py
python spike_aibotcn.py
```

Each script prints results and writes a fixture to `fixtures/<source>.json`.
```

- [ ] **Step 2: 写 `scripts/spike_hackernews.py`**

```python
"""
HackerNews spike: pull top stories, filter for AI keywords, output 10 items.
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
    matched: list[dict] = []
    for i, item_id in enumerate(ids):
        if len(matched) >= 10:
            break
        item = fetch_item(item_id)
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
    out_path.write_text(json.dumps(matched, ensure_ascii=False, indent=2), encoding="utf-8")

    print(f"Fetched {len(matched)} AI-matching items from {len(ids)} top stories")
    print(f"Wrote: {out_path}")
    for m in matched[:3]:
        print(f"  - [{m['external_id']}] {m['title']}")


if __name__ == "__main__":
    main()
```

- [ ] **Step 3: 写 `scripts/spike_arxiv.py`**

```python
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


def fetch_papers(max_results: int = 20) -> list[dict]:
    params = {
        "search_query": "cat:cs.AI",
        "sortBy": "submittedDate",
        "sortOrder": "descending",
        "max_results": max_results,
    }
    r = requests.get(API, params=params, timeout=15)
    r.raise_for_status()

    root = ET.fromstring(r.text)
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
            "title": title,
            "url": pdf_link or arxiv_id_url,
            "summary": summary[:500],
            "published_at": published,
        })
    return out


def main() -> None:
    papers = fetch_papers()
    out_path = Path(__file__).parent / "fixtures" / "arxiv.json"
    out_path.write_text(json.dumps(papers, ensure_ascii=False, indent=2), encoding="utf-8")

    print(f"Fetched {len(papers)} arXiv cs.AI papers")
    print(f"Wrote: {out_path}")
    for p in papers[:3]:
        print(f"  - [{p['external_id']}] {p['title'][:80]}")


if __name__ == "__main__":
    main()
```

- [ ] **Step 4: 安装依赖并运行**

```bash
cd scripts
python3 -m venv .venv
source .venv/bin/activate
pip install -r requirements.txt
python spike_hackernews.py
python spike_arxiv.py
```

**Expected output:**
- HN script 打印 "Fetched N AI-matching items"，N ≥ 3
- arXiv script 打印 "Fetched 20 arXiv cs.AI papers"
- `scripts/fixtures/hackernews.json` 和 `scripts/fixtures/arxiv.json` 文件存在且不为空

**If HN returns 0 matches:** 当天 top 100 可能没有 AI 新闻（罕见但可能）。降级为不过滤，先确认能拿到数据，回头再调关键词。

**If arXiv returns empty:** export.arxiv.org 偶尔限流。等 30 秒重跑一次。

- [ ] **Step 5: Commit**

```bash
git add scripts/
git commit -m "feat(spike): add HackerNews and arXiv probes

M0 Task 0.1: Verify two international sources are reachable.
- spike_hackernews.py: filter top 100 by AI keywords, output 10 items
- spike_arxiv.py: pull 20 latest cs.AI papers via Atom API
- Both write fixtures to scripts/fixtures/ for M2 unit tests"
```

---

### Task 0.2: 探测 36氪 AI 频道

**Files:**
- Create: `scripts/spike_kr36.py`
- Create: `scripts/fixtures/kr36_raw.html` (saved during probing)
- Create: `scripts/fixtures/kr36.json`

**Background:** 36氪没有公开稳定的 RSS。AI 频道入口：`https://36kr.com/information/AI`。前端是 Next.js SSR + 客户端水合。我们走两步策略：先抓 SSR 后的 HTML，从 `<script id="__NEXT_DATA__">` 提取 JSON（这是 Next.js 的常规模式），如果失败再 fallback 到 HTML 选择器。

- [ ] **Step 1: 写 `scripts/spike_kr36.py`，先尝试 __NEXT_DATA__ 路径**

```python
"""
36kr AI channel spike.
Strategy: parse Next.js __NEXT_DATA__ JSON (preferred) or DOM selectors (fallback).
"""
import json
import re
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

    # Walk JSON looking for an array of articles. Heuristic: list of dicts with title + id.
    items = _walk_for_articles(data)
    if not items:
        return None

    out: list[dict] = []
    for it in items[:20]:
        out.append({
            "external_id": str(it.get("itemId") or it.get("id") or it.get("entityId")),
            "title": it.get("templateMaterial", {}).get("widgetTitle") or it.get("title", ""),
            "url": _build_url(it),
            "summary": (it.get("templateMaterial", {}).get("widgetContent") or "")[:300],
            "published_at": it.get("publishTime") or it.get("createdAt"),
        })
    return [o for o in out if o["title"]]


def _walk_for_articles(node, depth: int = 0) -> list | None:
    """Recursively look for list of dicts that look like articles."""
    if depth > 8:
        return None
    if isinstance(node, list) and node and isinstance(node[0], dict):
        sample = node[0]
        keys = set(sample.keys())
        if {"itemId", "templateMaterial"} & keys or "widgetTitle" in str(sample):
            return node
    if isinstance(node, dict):
        for v in node.values():
            found = _walk_for_articles(v, depth + 1)
            if found:
                return found
    return None


def _build_url(item: dict) -> str:
    item_id = item.get("itemId") or item.get("id")
    if item_id:
        return f"https://36kr.com/p/{item_id}"
    return URL


def try_dom_fallback(html: str) -> list[dict]:
    """Fallback: look for article cards in rendered HTML."""
    soup = BeautifulSoup(html, "lxml")
    items: list[dict] = []
    # 多个候选选择器，依次尝试
    for selector in [
        "div.information-flow-item",
        "div.article-item",
        "a[href^='/p/']",
    ]:
        cards = soup.select(selector)
        if not cards:
            continue
        for card in cards[:20]:
            title_el = card.select_one("a.article-item-title, h3, .title")
            link_el = card.select_one("a[href^='/p/']") or title_el
            if not title_el or not link_el:
                continue
            href = link_el.get("href", "")
            if not href.startswith("http"):
                href = "https://36kr.com" + href
            external_id = href.rsplit("/", 1)[-1]
            items.append({
                "external_id": external_id,
                "title": title_el.get_text(strip=True),
                "url": href,
                "summary": None,
                "published_at": None,
            })
        if items:
            break
    return items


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
    out_path.write_text(json.dumps(items, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"Strategy: {strategy}")
    print(f"Fetched {len(items)} items")
    print(f"Wrote: {out_path}")
    for it in items[:3]:
        print(f"  - [{it['external_id']}] {it['title'][:80]}")


if __name__ == "__main__":
    main()
```

- [ ] **Step 2: 运行并查看结果**

```bash
source .venv/bin/activate
python spike_kr36.py
```

**Expected:** "Strategy: next_data" 或 "dom_fallback"，"Fetched N items" 其中 N ≥ 5。

**If FAILED:**
1. `open scripts/fixtures/kr36_raw.html` 在浏览器看页面是否正常加载
2. 在 Chrome DevTools 查找文章列表的 DOM 节点结构，更新 `try_dom_fallback` 的选择器
3. 如果 36氪强反爬（检测 UA 后返回空白），考虑替换源为 `https://36kr.com/feed`（如果有 RSS）或换成同类站

- [ ] **Step 3: 验证 fixture 内容质量**

```bash
python -c "
import json
from pathlib import Path
data = json.loads(Path('fixtures/kr36.json').read_text())
assert len(data) >= 5, f'too few items: {len(data)}'
for item in data:
    assert item['title'], 'empty title'
    assert item['url'].startswith('http'), f'invalid url: {item[\"url\"]}'
    assert item['external_id'], 'empty external_id'
print(f'✓ {len(data)} items, all valid')
"
```

- [ ] **Step 4: Commit**

```bash
git add scripts/spike_kr36.py scripts/fixtures/kr36*.{json,html}
git commit -m "feat(spike): add 36kr probe with NEXT_DATA + DOM fallback

M0 Task 0.2: Verify 36kr AI channel is scrapeable.
- spike_kr36.py: prefers Next.js __NEXT_DATA__ JSON, falls back to DOM selectors
- Save raw HTML and parsed JSON as fixtures for M2 tests"
```

---

### Task 0.3: 探测 AIbase Daily

**Files:**
- Create: `scripts/spike_aibase.py`
- Create: `scripts/fixtures/aibase_raw.html`
- Create: `scripts/fixtures/aibase.json`

**Background:** AIbase Daily 入口：`https://news.aibase.com/daily`。从前期联网调研看，是常规 HTML 列表（中英双语），每天 1 篇汇总文章，但每篇文章内含多条新闻条目。我们的策略是：抓最新 1-3 天的 daily，从每篇内提取条目。

- [ ] **Step 1: 写 `scripts/spike_aibase.py`，先抓索引页**

```python
"""
AIbase Daily spike.
Strategy:
1. Pull /daily index page → extract latest N daily article URLs
2. Pull each daily article → extract individual news items within
"""
import json
import re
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
}


def fetch(url: str) -> str:
    r = requests.get(url, headers=HEADERS, timeout=15)
    r.raise_for_status()
    return r.text


def parse_index(html: str) -> list[dict]:
    """Extract daily article list. Each daily is one entry of summary news."""
    soup = BeautifulSoup(html, "lxml")
    items: list[dict] = []
    # 候选选择器，依次尝试
    candidates = [
        "article.post-card",
        "div.article-item",
        "a[href*='/news/']",
        "li.list-item",
    ]
    for sel in candidates:
        cards = soup.select(sel)
        if len(cards) < 3:
            continue
        for card in cards[:20]:
            link_el = card if card.name == "a" else card.select_one("a")
            if not link_el:
                continue
            href = link_el.get("href", "")
            if not href:
                continue
            href = urljoin(INDEX_URL, href)
            title_el = card.select_one("h2, h3, .title, .post-title") or link_el
            title = title_el.get_text(strip=True)
            if not title or len(title) < 6:
                continue
            time_el = card.select_one("time, .date, .post-date")
            published = time_el.get("datetime") if time_el else None
            external_id = href.rstrip("/").rsplit("/", 1)[-1]
            items.append({
                "external_id": external_id,
                "title": title,
                "url": href,
                "summary": None,
                "published_at": published,
            })
        if items:
            break
    return items


def main() -> None:
    html = fetch(INDEX_URL)
    raw_path = Path(__file__).parent / "fixtures" / "aibase_raw.html"
    raw_path.write_text(html, encoding="utf-8")
    print(f"Saved raw HTML: {raw_path} ({len(html)} chars)")

    items = parse_index(html)
    if not items:
        print("⚠️  FAILED: no items found.")
        print("   Open aibase_raw.html in browser, inspect DOM, update selectors.")
        return

    out_path = Path(__file__).parent / "fixtures" / "aibase.json"
    out_path.write_text(json.dumps(items, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"Fetched {len(items)} daily entries")
    print(f"Wrote: {out_path}")
    for it in items[:3]:
        print(f"  - [{it['external_id']}] {it['title'][:80]}")


if __name__ == "__main__":
    main()
```

- [ ] **Step 2: 运行并验证**

```bash
python spike_aibase.py
```

**Expected:** "Fetched N daily entries"，N ≥ 5。

**If FAILED:** 重复 Task 0.2 Step 2 的失败处理流程：人工查 raw HTML，更新选择器候选列表。如果该站完全无法稳定抓取（频繁封 IP / 反爬严重），spike 报告中标记为"不可用"，spec 中标注为"V2 候选源"，从 MVP 5 源中移除并选择替代源（如 `huggingface.co/blog` 的 AI 板块）。

- [ ] **Step 3: 验证 fixture 质量**

```bash
python -c "
import json
from pathlib import Path
data = json.loads(Path('fixtures/aibase.json').read_text())
assert len(data) >= 5
print(f'✓ {len(data)} items')
"
```

- [ ] **Step 4: Commit**

```bash
git add scripts/spike_aibase.py scripts/fixtures/aibase*.{json,html}
git commit -m "feat(spike): add AIbase Daily probe

M0 Task 0.3: Verify AIbase Daily is scrapeable.
- spike_aibase.py: try multiple DOM selectors, write fixture
- Document selector path for M2 Rust impl"
```

---

### Task 0.4: 探测 ai-bot.cn

**Files:**
- Create: `scripts/spike_aibotcn.py`
- Create: `scripts/fixtures/aibotcn_raw.html`
- Create: `scripts/fixtures/aibotcn.json`

**Background:** ai-bot.cn 的每日 AI 资讯入口：`https://ai-bot.cn/daily-ai-news/`。是一个 WordPress 站，可能有原生 RSS。**优先尝试 RSS**（`/feed/` 或 `?feed=rss2`），失败再 HTML 解析。

- [ ] **Step 1: 写 `scripts/spike_aibotcn.py`**

```python
"""
ai-bot.cn daily AI news spike.
Strategy:
1. Try WordPress RSS endpoints first
2. Fallback to HTML scraping
"""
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
    "User-Agent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36",
}


def try_rss() -> list[dict] | None:
    for url in RSS_CANDIDATES:
        try:
            r = requests.get(url, headers=HEADERS, timeout=10)
            if r.status_code != 200 or "<rss" not in r.text and "<feed" not in r.text:
                continue
            feed = feedparser.parse(r.content)
            entries = feed.entries
            if not entries:
                continue
            print(f"✓ RSS works: {url} ({len(entries)} entries)")
            out: list[dict] = []
            for e in entries[:20]:
                out.append({
                    "external_id": e.get("id") or e.get("link"),
                    "title": e.get("title", ""),
                    "url": e.get("link", ""),
                    "summary": (e.get("summary") or "")[:300],
                    "published_at": e.get("published"),
                })
            return out
        except requests.RequestException:
            continue
    return None


def try_html() -> list[dict]:
    r = requests.get(INDEX_URL, headers=HEADERS, timeout=15)
    r.raise_for_status()
    raw_path = Path(__file__).parent / "fixtures" / "aibotcn_raw.html"
    raw_path.write_text(r.text, encoding="utf-8")
    print(f"Saved raw HTML: {raw_path} ({len(r.text)} chars)")

    soup = BeautifulSoup(r.text, "lxml")
    items: list[dict] = []
    for sel in ["article", "div.post", "li.post-item", "a[href*='/daily-ai-news/']"]:
        cards = soup.select(sel)
        if len(cards) < 3:
            continue
        for c in cards[:20]:
            link = c if c.name == "a" else c.select_one("a")
            if not link:
                continue
            href = urljoin(INDEX_URL, link.get("href", ""))
            title_el = c.select_one("h2, h3, .entry-title") or link
            title = title_el.get_text(strip=True)
            if not title:
                continue
            external_id = href.rstrip("/").rsplit("/", 1)[-1]
            items.append({
                "external_id": external_id,
                "title": title,
                "url": href,
                "summary": None,
                "published_at": None,
            })
        if items:
            break
    return items


def main() -> None:
    items = try_rss()
    strategy = "rss"
    if not items:
        items = try_html()
        strategy = "html"

    if not items:
        print("⚠️  FAILED: ai-bot.cn unreachable via both RSS and HTML")
        return

    out_path = Path(__file__).parent / "fixtures" / "aibotcn.json"
    out_path.write_text(json.dumps(items, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"Strategy: {strategy}")
    print(f"Fetched {len(items)} items")
    print(f"Wrote: {out_path}")
    for it in items[:3]:
        print(f"  - [{it['external_id']}] {it['title'][:80]}")


if __name__ == "__main__":
    main()
```

- [ ] **Step 2: 运行并验证**

```bash
python spike_aibotcn.py
```

- [ ] **Step 3: Commit**

```bash
git add scripts/spike_aibotcn.py scripts/fixtures/aibotcn*.{json,html}
git commit -m "feat(spike): add ai-bot.cn probe

M0 Task 0.4: Verify ai-bot.cn is reachable, prefer RSS over HTML.
- spike_aibotcn.py: try 3 RSS endpoints, fallback to HTML
- Document chosen strategy for M2 Rust impl"
```

---

### Task 0.5: M0 总结报告 + 决策

**Files:**
- Create: `docs/superpowers/specs/2026-05-04-m0-spike-report.md`

**Why a separate report:** spec 第 6.4 节列了 5 个源的"预期"实现路径。M0 跑完后，可能发现某个源不可达或采用了与 spec 不同的策略。Report 把实际选择固化下来，供 M2 实现时参考，**避免 M2 重新探索**。

- [ ] **Step 1: 写 `docs/superpowers/specs/2026-05-04-m0-spike-report.md`**

```markdown
# M0 Spike Report — News Source Reachability

**Date:** [填实际日期]
**Outcome:** [PASS / PARTIAL / FAIL]

## Summary

| Source | Status | Strategy | Items / run | Notes |
|---|---|---|---|---|
| HackerNews | ✅ PASS | Firebase API + AI keyword regex | [N] | 稳定；轮询 100 top stories |
| arXiv | ✅ PASS | Atom XML at export.arxiv.org | 20 | 稳定；偶尔限流，加 5s timeout |
| 36氪 | [✅/⚠️/❌] | [next_data / dom_fallback / failed] | [N] | [备注] |
| AIbase | [✅/⚠️/❌] | [选择器路径或 RSS URL] | [N] | [备注] |
| ai-bot.cn | [✅/⚠️/❌] | [rss / html] | [N] | [备注] |

## Per-Source Findings

### HackerNews
- API: `https://hacker-news.firebaseio.com/v0/topstories.json` + `/item/{id}.json`
- AI 关键词: [实际正则字符串]
- 单次拉取: top 100 → 过滤 → 取前 10
- Rate limit: 未观察到；保守每个 item 间隔 0.2s

### arXiv
- API: `http://export.arxiv.org/api/query?search_query=cat:cs.AI&sortBy=submittedDate&max_results=20`
- 解析: Atom XML (entry → id, title, summary, published, link[title=pdf])
- Rate limit: 官方建议 ≥ 3 秒间隔；MVP 频率 24h 一次完全无虞

### 36氪
- URL: [实际验证可行的 URL]
- 解析策略: [next_data / dom_fallback]
- 关键选择器: [如果是 dom_fallback，列出实际可用的 selector]
- 字段映射: [实际 JSON 字段 → NewsItem 字段]
- 备注: [反爬强度 / 是否需要 cookie / 是否需要降速]

### AIbase
- URL: [实际]
- 解析策略: [实际]
- 关键选择器: [实际]
- 备注: [实际]

### ai-bot.cn
- URL: [实际]
- 解析策略: [rss / html]
- RSS endpoint: [如果用 RSS，列出可用的那个]
- 备注: [实际]

## 决策

[根据 spike 结果，列出对 spec 的修改/确认]

- [ ] 5 源全部通过：M2 按 spec 实现
- [ ] X 个源失败/不稳定：替换为 [候选源] 或移到 V2
- [ ] X 个源需要 cookie / 复杂头：[具体处理方式，例如加 UA 池或迁移到 opencli]

## M2 实施时的固化要点

把每个源的实际 URL、选择器、字段映射、退避参数列在这里，M2 直接 copy。

(填表)
```

- [ ] **Step 2: 跑完 4 个 spike 脚本后，根据实际结果填 report**

需要等所有 spike 都跑过才能填准确。回到此步骤前先确保 `scripts/fixtures/` 下有 5 个 JSON 文件（hackernews/arxiv/kr36/aibase/aibotcn）。

- [ ] **Step 3: 决策点 — 是否调整 spec**

如果 report 中有 "X 个源失败"，停下来评估：
- 失败 1 个：用替换源（如 huggingface blog / Google News AI 标签 / Feedly），更新 spec 第 6.4 节
- 失败 2 个以上：可能需要重新讨论 MVP 内容范围，回到 brainstorming 阶段调整

如果 5 个全过：直接进 M1。

- [ ] **Step 4: Commit M0 完成**

```bash
git add docs/superpowers/specs/2026-05-04-m0-spike-report.md
git commit -m "docs: M0 spike report — 5 sources verified

Outcome: [PASS/PARTIAL]
- HackerNews + arXiv: stable public APIs
- 36kr/AIbase/ai-bot.cn: [strategies documented]
- M2 implementation will use the URLs/selectors documented here"
git tag m0-complete
```

---

## M0 完成验收

- [ ] `scripts/fixtures/` 下有 5 个 JSON 文件（hackernews / arxiv / kr36 / aibase / aibotcn），每个至少 5 条数据
- [ ] `docs/superpowers/specs/2026-05-04-m0-spike-report.md` 已填写完整
- [ ] git tag `m0-complete` 已打
- [ ] 决策已明确：所有源能进 M2，或已确定替换方案

**通过后**：我会展开 M1-M6 的详细 plan。

---

# M1 · Tauri 壳 + NSWindow 桥接 + SQLite

**目标**：一个空 Tauri 应用启动后，窗口出现在 macOS 桌面部件层（在所有窗口之后、壁纸之上）；SQLite DB 文件在用户数据目录创建好，schema 完整，5 个默认源已 seed。

**预计耗时**：3-5 小时

---

### Task 1.1: Scaffold Tauri + React + TypeScript 项目

**Files:**
- Create: `package.json`, `pnpm-lock.yaml`, `tsconfig.json`, `vite.config.ts`, `tailwind.config.js`, `postcss.config.js`, `index.html`
- Create: `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `src-tauri/build.rs`, `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`
- Create: `src/main.tsx`, `src/App.tsx`, `src/index.css`

- [ ] **Step 1: 安装 Tauri CLI（如已装可跳过）**

```bash
# 验证 Rust 工具链
rustc --version && cargo --version
# 如未装：curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# 验证 pnpm
pnpm --version
# 如未装：npm install -g pnpm

# 验证 Node.js >= 20
node --version
```

**Expected:** 三个工具都有版本号输出。

- [ ] **Step 2: 用 `create-tauri-app` 脚手架（在项目根目录运行，注意当前目录是 `新闻素材抓取/`）**

```bash
pnpm create tauri-app@latest news-widget-app --template react-ts --manager pnpm --identifier com.zhangapple.news-widget
```

**关键参数说明：**
- `--template react-ts`: React + TypeScript 模板
- `--identifier`: macOS bundle ID，用反向域名

脚手架会创建一个 `news-widget-app/` 子目录。**我们不要这个嵌套**，目标是工程文件直接在 `新闻素材抓取/` 根。

- [ ] **Step 3: 把脚手架内容上提到根目录**

```bash
# 把内容上提，scripts/ 和 docs/ 已经在根，要保留
mv news-widget-app/src ./src-fresh
mv news-widget-app/src-tauri ./src-tauri
mv news-widget-app/index.html ./
mv news-widget-app/package.json ./
mv news-widget-app/tsconfig.json ./
mv news-widget-app/tsconfig.node.json ./
mv news-widget-app/vite.config.ts ./
mv news-widget-app/public ./public 2>/dev/null || true

# 替换 src（脚手架的 src 不要，自己写）
rm -rf news-widget-app
mkdir -p src
mv src-fresh/main.tsx src-fresh/vite-env.d.ts src/ 2>/dev/null
rm -rf src-fresh
```

**Expected dir 结构：**

```
新闻素材抓取/
├─ docs/, scripts/, .git/, .gitignore        # 已存在
├─ src/                                       # 新（前端）
├─ src-tauri/                                 # 新（Rust）
├─ public/, index.html, package.json
├─ tsconfig.json, tsconfig.node.json, vite.config.ts
└─ pnpm-lock.yaml（pnpm install 后才有）
```

- [ ] **Step 4: 安装前端依赖 + 验证开发模式能起**

```bash
pnpm install
pnpm tauri dev
```

**Expected:** 一个空白白色窗口跳出来，写着 "Vite + React" 的脚手架欢迎页。控制台无 error。

`Ctrl+C` 关掉。

- [ ] **Step 5: Commit 脚手架**

```bash
git add .
git commit -m "feat(scaffold): bootstrap Tauri 2 + React + TypeScript

M1 Task 1.1: pnpm create tauri-app result, hoisted to repo root.
- src-tauri/ for Rust backend
- src/ for React frontend
- Vite + pnpm + tauri dev verified locally"
```

---

### Task 1.2: 添加项目所需依赖（Rust + 前端）

**Files:**
- Modify: `src-tauri/Cargo.toml`
- Modify: `package.json`
- Modify: `src-tauri/tauri.conf.json`

- [ ] **Step 1: 在 `src-tauri/Cargo.toml` 添加 Rust 依赖**

打开 `src-tauri/Cargo.toml`，在 `[dependencies]` 下添加：

```toml
[dependencies]
tauri = { version = "2", features = [] }
tauri-plugin-opener = "2"
tauri-plugin-autostart = "2"
tauri-plugin-single-instance = "2"
tokio = { version = "1", features = ["full"] }
reqwest = { version = "0.12", default-features = false, features = ["rustls-tls", "json", "gzip"] }
scraper = "0.20"
quick-xml = { version = "0.36", features = ["serialize"] }
rusqlite = { version = "0.32", features = ["bundled"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
chrono = { version = "0.4", features = ["serde"] }
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
tracing-appender = "0.2"
thiserror = "1"
anyhow = "1"
async-trait = "0.1"
once_cell = "1"

[target.'cfg(target_os = "macos")'.dependencies]
objc2 = "0.5"
objc2-app-kit = { version = "0.2", features = ["NSWindow", "NSScreen", "NSWorkspace"] }
objc2-foundation = "0.2"
```

- [ ] **Step 2: 在 `package.json` 添加前端依赖**

```bash
pnpm add @tauri-apps/api @tauri-apps/plugin-opener @tauri-apps/plugin-autostart \
  zustand framer-motion clsx
pnpm add -D tailwindcss postcss autoprefixer @types/node
```

- [ ] **Step 3: 初始化 Tailwind + 配置 immersive 主题**

```bash
pnpm dlx tailwindcss init -p
```

替换 `tailwind.config.js`：

```js
/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        bg: {
          primary: "#0c0e14",
          surface: "rgba(255,255,255,0.04)",
          "surface-hover": "rgba(255,255,255,0.07)",
        },
        accent: {
          cyan: "#7dd3fc",
          "cyan-glow": "rgba(125,211,252,0.4)",
        },
        text: {
          primary: "#e4e6eb",
          secondary: "#8b92a5",
          tertiary: "#5b6374",
        },
        source: {
          hn: "#ff6600",
          arxiv: "#b31b1b",
          kr36: "#00cc66",
          aibase: "#7c8cff",
          aibotcn: "#ff8fa3",
        },
      },
      fontFamily: {
        zh: ['"PingFang SC"', '"Noto Sans SC"', "sans-serif"],
        en: ['"Space Grotesk"', '"SF Pro Display"', "sans-serif"],
        mono: ['"JetBrains Mono"', '"SF Mono"', "monospace"],
      },
      transitionTimingFunction: {
        "out-expo": "cubic-bezier(0.16, 1, 0.3, 1)",
      },
      borderColor: {
        subtle: "rgba(255,255,255,0.08)",
      },
    },
  },
  plugins: [],
};
```

替换 `src/index.css`：

```css
@tailwind base;
@tailwind components;
@tailwind utilities;

@layer base {
  html, body, #root {
    @apply h-full m-0 p-0 overflow-hidden;
  }
  body {
    @apply bg-transparent text-text-primary font-zh antialiased;
    -webkit-font-smoothing: antialiased;
  }
}

@media (prefers-reduced-motion: reduce) {
  *, *::before, *::after {
    animation-duration: 0ms !important;
    transition-duration: 0ms !important;
  }
}
```

- [ ] **Step 4: 跑一遍 cargo check 和 pnpm dev 确保依赖配置无误**

```bash
cd src-tauri && cargo check && cd ..
pnpm tauri dev
```

**Expected:** Rust 依赖解析成功，Tauri 窗口仍能弹出（白屏正常，因为还没写新前端）。

- [ ] **Step 5: Commit**

```bash
git add .
git commit -m "feat(deps): add Rust + frontend dependencies for S1

M1 Task 1.2: Lock dependency tree per spec section 10.5.
- Rust: tauri-plugin-{opener,autostart,single-instance}, tokio, reqwest,
        scraper, quick-xml, rusqlite, tracing, objc2 (macOS)
- Frontend: zustand, framer-motion, clsx, tailwindcss
- Configure Tailwind with immersive deep-space theme tokens"
```

---

### Task 1.3: macOS NSWindow 桥接（桌面部件层）

**Files:**
- Create: `src-tauri/src/macos_window.rs`
- Modify: `src-tauri/src/lib.rs` (or `main.rs`，看 scaffold 创建的是哪个) — wire setup hook

- [ ] **Step 1: 写 `src-tauri/src/macos_window.rs`**

```rust
//! macOS-only NSWindow bridge: 把 Tauri 窗口设到桌面部件层 + 全空间可见。
//!
//! Spec ref: section 8 "窗口行为（macOS 桌面部件层）"

#![cfg(target_os = "macos")]

use objc2::msg_send;
use objc2_app_kit::NSWindow;
use objc2_foundation::NSInteger;

/// NSNormalWindowLevel = 0；widget 层用 -1（在普通窗口下，桌面图标上）。
const WIDGET_WINDOW_LEVEL: NSInteger = -1;

/// NSWindowCollectionBehaviorCanJoinAllSpaces = 1 << 0
/// NSWindowCollectionBehaviorStationary       = 1 << 4
const COLLECTION_BEHAVIOR: u64 = (1 << 0) | (1 << 4);

/// Apply desktop-widget styling to a Tauri NSWindow.
///
/// # Safety
/// `ns_window` 必须是合法的 `NSWindow*`。Tauri 的 `window.ns_window()` 返回的是合法指针。
pub unsafe fn apply_widget_style(ns_window: *mut std::ffi::c_void) -> Result<(), String> {
    if ns_window.is_null() {
        return Err("ns_window pointer is null".into());
    }
    let window = ns_window as *mut NSWindow;
    let _: () = msg_send![&*window, setLevel: WIDGET_WINDOW_LEVEL];
    let _: () = msg_send![&*window, setCollectionBehavior: COLLECTION_BEHAVIOR];
    tracing::info!("applied widget window style");
    Ok(())
}

/// 读主屏的可见 frame（不含菜单栏/Dock）。返回 (width, height)。
pub unsafe fn main_screen_size() -> Option<(f64, f64)> {
    use objc2_app_kit::NSScreen;
    let screen: Option<&NSScreen> = NSScreen::mainScreen(objc2_foundation::MainThreadMarker::new()?);
    let screen = screen?;
    let frame = screen.visibleFrame();
    Some((frame.size.width, frame.size.height))
}
```

**注意：** `objc2-app-kit` 的 `NSScreen::mainScreen` 签名要求 `MainThreadMarker`。setup hook 在主线程跑，所以能拿到。

- [ ] **Step 2: 在 lib.rs (或 main.rs，依实际为准) 的 setup 钩子调用 bridge**

打开 `src-tauri/src/lib.rs`（Tauri 2 默认入口），定位到 `pub fn run()` 函数。在 `Builder::default()` 链上加 `setup`：

```rust
mod macos_window;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let window = app.get_webview_window("main")
                .ok_or("main window not found")?;

            // 1. 按主屏 1/6 计算窗口大小
            #[cfg(target_os = "macos")]
            unsafe {
                if let Some((sw, sh)) = macos_window::main_screen_size() {
                    let target_w = (sw / 6.0).clamp(280.0, 480.0);
                    let target_h = (target_w * 0.9).clamp(280.0, 500.0);
                    window.set_size(tauri::LogicalSize::new(target_w, target_h))
                        .map_err(|e| e.to_string())?;
                    // 默认放在右上角，留 16px 边距
                    let pos_x = sw - target_w - 16.0;
                    let pos_y = 16.0;
                    window.set_position(tauri::LogicalPosition::new(pos_x, pos_y))
                        .map_err(|e| e.to_string())?;
                }

                // 2. 设置窗口为部件层
                let ns_window = window.ns_window().map_err(|e| e.to_string())?;
                if let Err(e) = macos_window::apply_widget_style(ns_window) {
                    tracing::warn!("failed to apply widget style: {} (degraded to normal window)", e);
                }
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

如果原来的 `lib.rs` 没有 `Manager` use，加上。

- [ ] **Step 3: 配置 `tauri.conf.json` 让窗口透明、无边框、不在 Dock**

打开 `src-tauri/tauri.conf.json`，找到 `app.windows[0]`，替换为：

```json
{
  "label": "main",
  "title": "News Widget",
  "width": 320,
  "height": 288,
  "minWidth": 280,
  "minHeight": 280,
  "maxWidth": 480,
  "maxHeight": 500,
  "resizable": false,
  "decorations": false,
  "transparent": true,
  "alwaysOnTop": false,
  "skipTaskbar": true,
  "visibleOnAllWorkspaces": true
}
```

并在 `app` 对象顶层加：

```json
"macOSPrivateApi": true
```

（启用 transparent 必要）

- [ ] **Step 4: 跑 dev 验证窗口出现在桌面部件层**

```bash
pnpm tauri dev
```

**预期行为：**
1. 窗口出现在屏幕右上角，大小约屏幕宽 1/6
2. 窗口透明（默认 React 模板背景白色，先这样；M3 会改成深色）
3. 用 `Cmd+Tab` 切到其他 app，News Widget 窗口被覆盖
4. 用 `F11` 或"显示桌面"手势，窗口可见

**如果窗口不在右上角：** 检查 `LogicalPosition` 的 y 坐标基准（macOS 是从屏幕底部往上数还是顶部往下数因 Tauri API 而异）。如果偏了，调成 `pos_y = 16.0` 不对就试 `pos_y = sh - target_h - 16.0`。

**如果窗口透明失效：** 确认 `tauri.conf.json` 的 `macOSPrivateApi: true` 已加。

- [ ] **Step 5: Commit**

```bash
git add .
git commit -m "feat(macos): wire NSWindow bridge for desktop-widget level

M1 Task 1.3: Window now lives below normal windows, above desktop icons.
- src-tauri/src/macos_window.rs: setLevel(-1) + setCollectionBehavior(All|Stationary)
- setup hook reads main screen size, computes 1/6 window, positions top-right
- tauri.conf.json: transparent + decorations:false + macOSPrivateApi"
```

---

### Task 1.4: SQLite Schema + DAO 层

**Files:**
- Create: `src-tauri/src/db/mod.rs`
- Create: `src-tauri/src/db/schema.rs`
- Create: `src-tauri/src/db/queries.rs`
- Create: `src-tauri/tests/db_test.rs`
- Modify: `src-tauri/src/lib.rs` — 在 setup 中初始化 DB

**TDD：每个 query 函数都先写测试，再实现。**

- [ ] **Step 1: 写 `src-tauri/src/db/schema.rs`（DDL 定义）**

```rust
//! SQLite schema. Spec ref: section 5.

pub const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS sources (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    config_json TEXT,
    enabled INTEGER NOT NULL DEFAULT 1,
    refresh_interval_sec INTEGER NOT NULL DEFAULT 3600,
    last_fetched_at INTEGER,
    last_error TEXT
);

CREATE TABLE IF NOT EXISTS news_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source_id TEXT NOT NULL,
    external_id TEXT NOT NULL,
    title TEXT NOT NULL,
    url TEXT NOT NULL,
    summary TEXT,
    published_at INTEGER NOT NULL,
    fetched_at INTEGER NOT NULL,
    UNIQUE(source_id, external_id),
    FOREIGN KEY (source_id) REFERENCES sources(id)
);

CREATE INDEX IF NOT EXISTS idx_news_published ON news_items(published_at DESC);
CREATE INDEX IF NOT EXISTS idx_news_source ON news_items(source_id, published_at DESC);

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#;

pub const DEFAULT_SOURCES: &[(&str, &str, &str)] = &[
    ("hackernews", "Hacker News", "http"),
    ("arxiv",      "arXiv cs.AI", "http"),
    ("kr36",       "36氪 AI",     "http"),
    ("aibase",     "AIbase Daily","http"),
    ("aibotcn",    "AI 工具集",   "http"),
];
```

- [ ] **Step 2: 写 `src-tauri/src/db/mod.rs`（连接管理 + 初始化）**

```rust
//! Database module: connection pool + initialization.
pub mod queries;
pub mod schema;

use rusqlite::Connection;
use std::path::Path;
use std::sync::Mutex;

/// 全局 DB 句柄。Tauri 把它放到 State 里。
pub struct Db(pub Mutex<Connection>);

impl Db {
    /// Open or create DB at given path, run schema, seed default sources.
    pub fn init(path: &Path) -> rusqlite::Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(schema::SCHEMA_SQL)?;
        Self::seed_defaults(&conn)?;
        Ok(Db(Mutex::new(conn)))
    }

    fn seed_defaults(conn: &Connection) -> rusqlite::Result<()> {
        for (id, name, kind) in schema::DEFAULT_SOURCES {
            conn.execute(
                "INSERT OR IGNORE INTO sources (id, name, kind, config_json, enabled, refresh_interval_sec)
                 VALUES (?1, ?2, ?3, ?4, 1, 3600)",
                rusqlite::params![id, name, kind, "{}"],
            )?;
        }
        Ok(())
    }
}
```

- [ ] **Step 3: 写测试 `src-tauri/tests/db_test.rs`（先红）**

```rust
//! Integration tests for DB module.
use news_widget_app_lib::db::Db;
use std::path::PathBuf;

fn temp_db_path() -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("news-widget-test-{}.sqlite", uuid::Uuid::new_v4()));
    p
}

#[test]
fn init_creates_schema_and_seeds() {
    let path = temp_db_path();
    let db = Db::init(&path).expect("init failed");
    let conn = db.0.lock().unwrap();

    // sources 表存在 + 5 条默认记录
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM sources", [], |r| r.get(0))
        .expect("query sources count");
    assert_eq!(count, 5, "should have 5 default sources");

    // news_items 表存在（空）
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM news_items", [], |r| r.get(0))
        .expect("query news_items count");
    assert_eq!(count, 0);

    // 二次 init 不应该报错（idempotent）
    drop(conn);
    drop(db);
    let _db2 = Db::init(&path).expect("re-init failed");

    std::fs::remove_file(&path).ok();
}
```

注意：crate 名是 `news_widget_app_lib`（脚手架默认），如果不同请用 `cargo metadata --format-version 1 | grep "name"` 确认。

在 `src-tauri/Cargo.toml` 的 `[dev-dependencies]` 加：

```toml
[dev-dependencies]
uuid = { version = "1", features = ["v4"] }
```

- [ ] **Step 4: 把 `db` 模块加到 `lib.rs`，运行测试**

在 `src-tauri/src/lib.rs` 顶部加：

```rust
pub mod db;
mod macos_window;
```

跑测试：

```bash
cd src-tauri
cargo test --test db_test
```

**Expected: PASS**（如果 init 实现正确）。如果失败，看错误信息修 init/schema。

- [ ] **Step 5: 在 setup hook 中实例化 Db 并放入 State**

修改 `src-tauri/src/lib.rs` 的 `setup`：

```rust
.setup(|app| {
    use tauri::Manager;

    // ... 原有的 macos window 代码

    // 初始化 DB
    let db_path = app.path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("news.sqlite");
    let db = db::Db::init(&db_path).map_err(|e| e.to_string())?;
    app.manage(db);
    tracing::info!("db initialized at {:?}", db_path);

    Ok(())
})
```

- [ ] **Step 6: 运行 dev 一次确认 DB 文件被创建**

```bash
pnpm tauri dev
```

启动后用另一个终端验证：

```bash
ls -la "$HOME/Library/Application Support/com.zhangapple.news-widget/news.sqlite"
sqlite3 "$HOME/Library/Application Support/com.zhangapple.news-widget/news.sqlite" \
  "SELECT id, name FROM sources;"
```

**Expected:** 文件存在，5 条 source 记录。`Ctrl+C` 退出 dev。

- [ ] **Step 7: Commit**

```bash
git add .
git commit -m "feat(db): SQLite schema + DAO with default sources seed

M1 Task 1.4: Persistent storage backbone.
- db/schema.rs: sources / news_items / settings tables (spec section 5)
- db/mod.rs: idempotent init that seeds 5 default sources
- tests/db_test.rs: verify schema creation and seed
- lib.rs: instantiate Db in setup hook, store in Tauri State"
```

---

### Task 1.5: 验收 M1

**Files:** 无修改

- [ ] **Step 1: 全量跑测试**

```bash
cd src-tauri
cargo fmt --check
cargo clippy -- -D warnings
cargo test
```

**Expected:** 三命令全 PASS。

- [ ] **Step 2: 手动验收 checklist**

```bash
pnpm tauri dev
```

依次检查：

- [ ] 窗口出现在屏幕右上角
- [ ] 窗口透明（背景能透出桌面）
- [ ] 切到 Cmd+Tab 时 News Widget 不在 app 列表
- [ ] 用"显示桌面"手势能看到窗口
- [ ] DB 文件存在且 5 个默认 source 已写入
- [ ] 控制台无 ERROR 日志（WARN 可接受）

- [ ] **Step 3: M1 完成 commit + tag**

```bash
git tag m1-complete
git log --oneline | head -5
```

---

## M1 完成验收

- [ ] Tauri 项目能 `pnpm tauri dev` 启动
- [ ] 窗口在桌面部件层（被普通窗口覆盖、显示桌面时可见）
- [ ] DB 文件创建于 `~/Library/Application Support/com.zhangapple.news-widget/news.sqlite`
- [ ] DB 5 个默认 source 已 seed
- [ ] `cargo test` 全绿
- [ ] git tag `m1-complete` 已打

**通过后** 进入 M2：实现 5 个 Provider + Scheduler。

---

# M2 · 5 个 Provider + Scheduler

**目标**：5 个 `SourceProvider` 实现都通过 TDD（用 M0 的 fixture 做单测），Scheduler 能并发跑所有 enabled 源、单源失败用退避不影响其他、新条目通过 Tauri event 推给前端。

**依赖**：M0 fixtures（在 `scripts/fixtures/`）。我们把它们 copy 到 `src-tauri/tests/fixtures/`（避免单测依赖 scripts/ 目录）。

**预计耗时**：6-9 小时

---

### Task 2.1: SourceProvider trait + 类型定义

**Files:**
- Create: `src-tauri/src/providers/mod.rs`
- Create: `src-tauri/src/providers/types.rs`
- Modify: `src-tauri/src/lib.rs` — 加 `pub mod providers;`

- [ ] **Step 1: 写 `src-tauri/src/providers/types.rs`**

```rust
//! Public types for source providers. Spec ref: section 6.1.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewsItem {
    pub external_id: String,
    pub title: String,
    pub url: String,
    pub summary: Option<String>,
    pub published_at: DateTime<Utc>,
}

#[derive(thiserror::Error, Debug)]
pub enum ProviderError {
    #[error("network error: {0}")]
    Network(#[from] reqwest::Error),
    #[error("parse error: {0}")]
    Parse(String),
    #[error("rate limited")]
    RateLimit,
    #[error("timeout")]
    Timeout,
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}
```

- [ ] **Step 2: 写 `src-tauri/src/providers/mod.rs`（trait + registry）**

```rust
//! SourceProvider trait + provider registry.
pub mod types;

pub mod aibase;
pub mod aibotcn;
pub mod arxiv;
pub mod hackernews;
pub mod kr36;

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;

pub use types::{NewsItem, ProviderError};

#[async_trait]
pub trait SourceProvider: Send + Sync {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;

    /// 拉取该源最新的新闻条目。`config` 是源的 `config_json` 反序列化。
    async fn fetch(&self, config: &serde_json::Value) -> Result<Vec<NewsItem>, ProviderError>;
}

/// 返回所有可用 provider 的注册表。
pub fn registry() -> HashMap<&'static str, Arc<dyn SourceProvider>> {
    let mut m: HashMap<&'static str, Arc<dyn SourceProvider>> = HashMap::new();
    m.insert("hackernews", Arc::new(hackernews::HackerNewsSource::new()));
    m.insert("arxiv",      Arc::new(arxiv::ArxivSource::new()));
    m.insert("kr36",       Arc::new(kr36::Kr36Source::new()));
    m.insert("aibase",     Arc::new(aibase::AIbaseSource::new()));
    m.insert("aibotcn",    Arc::new(aibotcn::AiBotCnSource::new()));
    m
}
```

- [ ] **Step 3: 占位 5 个 provider 文件让 cargo check 通过**

每个文件先写一个空骨架，下面任务再填实现。

`src-tauri/src/providers/hackernews.rs`：

```rust
use async_trait::async_trait;
use crate::providers::{NewsItem, ProviderError, SourceProvider};

pub struct HackerNewsSource;
impl HackerNewsSource { pub fn new() -> Self { Self } }

#[async_trait]
impl SourceProvider for HackerNewsSource {
    fn id(&self) -> &'static str { "hackernews" }
    fn display_name(&self) -> &'static str { "Hacker News" }
    async fn fetch(&self, _config: &serde_json::Value) -> Result<Vec<NewsItem>, ProviderError> {
        unimplemented!("see Task 2.2")
    }
}
```

复制 5 份这样的骨架（改 struct 名和 id/display_name）。结构都一样，所以这步只是占位。

- [ ] **Step 4: 把 providers 注册到 lib.rs**

`src-tauri/src/lib.rs` 顶部：

```rust
pub mod db;
pub mod providers;
mod macos_window;
```

- [ ] **Step 5: cargo check + commit**

```bash
cd src-tauri && cargo check
git add .
git commit -m "feat(providers): add SourceProvider trait + 5 stub implementations

M2 Task 2.1: Define the contract; concrete fetches come in Tasks 2.2-2.6.
- types::{NewsItem, ProviderError}
- mod.rs::registry() returns all 5 providers (currently unimplemented!)
- Each provider has its own file under providers/"
```

---

### Task 2.2: HackerNewsSource 实现 (TDD)

**Files:**
- Modify: `src-tauri/src/providers/hackernews.rs`
- Create: `src-tauri/tests/fixtures/hackernews_topstories.json` (复制自 spike)
- Create: `src-tauri/tests/fixtures/hackernews_item_42.json` (单个 item，从真实 API 抓一个)
- Create: `src-tauri/tests/provider_hackernews_test.rs`

- [ ] **Step 1: 准备 fixture**

```bash
mkdir -p src-tauri/tests/fixtures
# top stories 列表：从 spike 输出复制；它是 ID 数组而非整个 item，再单独抓一个 item
curl -s "https://hacker-news.firebaseio.com/v0/topstories.json" | head -c 4000 > src-tauri/tests/fixtures/hackernews_topstories.json
# 抓一个真实 story item 作 fixture
ITEM_ID=$(curl -s "https://hacker-news.firebaseio.com/v0/topstories.json" | python3 -c "import sys,json; print(json.load(sys.stdin)[0])")
curl -s "https://hacker-news.firebaseio.com/v0/item/$ITEM_ID.json" > src-tauri/tests/fixtures/hackernews_item_sample.json
```

确认两个 JSON 文件不为空。

- [ ] **Step 2: 写测试 `src-tauri/tests/provider_hackernews_test.rs`（先红）**

```rust
//! HackerNews provider unit tests using local fixtures.
//! Network calls are stubbed via wiremock or the parser is split out.
//!
//! Strategy: 把 HTTP 抓取与解析分离。`parse_item` / `filter_ai` 是纯函数，可单测。

use news_widget_app_lib::providers::hackernews::{filter_ai_titles, parse_item};

#[test]
fn parse_item_extracts_news_item() {
    let json = include_str!("fixtures/hackernews_item_sample.json");
    let item = parse_item(json).expect("parse failed");
    assert!(!item.title.is_empty(), "title should not be empty");
    assert!(item.url.starts_with("http"), "url should be http(s): {}", item.url);
    assert!(!item.external_id.is_empty());
}

#[test]
fn filter_ai_titles_keeps_relevant_only() {
    let titles = vec![
        "OpenAI releases new GPT".to_string(),
        "How to train your puppy".to_string(),
        "Anthropic Claude can code".to_string(),
        "10 cooking tips".to_string(),
        "DeepSeek beats benchmark".to_string(),
    ];
    let filtered = filter_ai_titles(titles.iter().map(|s| s.as_str()));
    assert_eq!(filtered.len(), 3);
    assert!(filtered.contains(&0));
    assert!(filtered.contains(&2));
    assert!(filtered.contains(&4));
}

#[test]
fn filter_excludes_substring_only_matches() {
    let titles = vec!["aircraft engineering".to_string()];  // 含 "ai" 子串但不是 AI
    let filtered = filter_ai_titles(titles.iter().map(|s| s.as_str()));
    assert!(filtered.is_empty(), "AI keyword must respect word boundary");
}
```

- [ ] **Step 3: 实现 `src-tauri/src/providers/hackernews.rs`**

```rust
//! HackerNews provider. Source: https://github.com/HackerNews/API
//!
//! Strategy: pull /v0/topstories.json (array of IDs), fetch each /v0/item/{id}.json,
//! filter by AI keywords, return first 10.

use async_trait::async_trait;
use chrono::{DateTime, TimeZone, Utc};
use once_cell::sync::Lazy;
use regex::Regex;
use serde::Deserialize;

use crate::providers::{NewsItem, ProviderError, SourceProvider};

const TOP_URL: &str = "https://hacker-news.firebaseio.com/v0/topstories.json";
const ITEM_URL: &str = "https://hacker-news.firebaseio.com/v0/item/{}.json";
const TARGET_COUNT: usize = 10;
const MAX_FETCHES: usize = 80;

static AI_PATTERN: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)\b(AI|LLM|GPT|Claude|Gemini|OpenAI|Anthropic|DeepSeek|Llama|Mistral|transformer|neural network|machine learning|artificial intelligence)\b"
    ).unwrap()
});

#[derive(Debug, Deserialize)]
struct HnItem {
    id: u64,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    time: Option<i64>,
    #[serde(rename = "type", default)]
    item_type: Option<String>,
}

pub struct HackerNewsSource {
    client: reqwest::Client,
}

impl HackerNewsSource {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .expect("client");
        Self { client }
    }
}

/// Pure parser: deserialize one item JSON → NewsItem. Returns Err if the JSON
/// is not a "story" type or required fields missing.
pub fn parse_item(json: &str) -> Result<NewsItem, ProviderError> {
    let item: HnItem =
        serde_json::from_str(json).map_err(|e| ProviderError::Parse(e.to_string()))?;
    if item.item_type.as_deref() != Some("story") {
        return Err(ProviderError::Parse("not a story".into()));
    }
    let title = item.title.ok_or_else(|| ProviderError::Parse("no title".into()))?;
    let url = item
        .url
        .unwrap_or_else(|| format!("https://news.ycombinator.com/item?id={}", item.id));
    let time = item.time.unwrap_or(0);
    let published_at = Utc.timestamp_opt(time, 0).single().unwrap_or_else(Utc::now);
    Ok(NewsItem {
        external_id: item.id.to_string(),
        title,
        url,
        summary: None,
        published_at,
    })
}

/// Pure filter: return indices of titles that match AI keywords.
pub fn filter_ai_titles<'a>(titles: impl IntoIterator<Item = &'a str>) -> Vec<usize> {
    titles
        .into_iter()
        .enumerate()
        .filter(|(_, t)| AI_PATTERN.is_match(t))
        .map(|(i, _)| i)
        .collect()
}

#[async_trait]
impl SourceProvider for HackerNewsSource {
    fn id(&self) -> &'static str { "hackernews" }
    fn display_name(&self) -> &'static str { "Hacker News" }

    async fn fetch(&self, _config: &serde_json::Value) -> Result<Vec<NewsItem>, ProviderError> {
        // 1. fetch top story IDs
        let ids: Vec<u64> = self
            .client
            .get(TOP_URL)
            .send()
            .await?
            .json()
            .await?;

        let ids = ids.into_iter().take(MAX_FETCHES).collect::<Vec<_>>();

        // 2. concurrently fetch items
        use futures_util::future::join_all;
        let fetches = ids.iter().map(|id| {
            let url = ITEM_URL.replacen("{}", &id.to_string(), 1);
            let client = self.client.clone();
            async move {
                let resp = client.get(&url).send().await.ok()?;
                resp.text().await.ok()
            }
        });
        let bodies: Vec<Option<String>> = join_all(fetches).await;

        // 3. parse and filter
        let mut out: Vec<NewsItem> = Vec::with_capacity(TARGET_COUNT);
        for body in bodies.into_iter().flatten() {
            if out.len() >= TARGET_COUNT { break; }
            if let Ok(item) = parse_item(&body) {
                if AI_PATTERN.is_match(&item.title) {
                    out.push(item);
                }
            }
        }
        Ok(out)
    }
}
```

加依赖到 `src-tauri/Cargo.toml`：

```toml
[dependencies]
# ... 已有
regex = "1"
futures-util = "0.3"
```

- [ ] **Step 4: 跑测试 + 跑一次真实 fetch**

```bash
cd src-tauri
cargo test --test provider_hackernews_test
```

**Expected: 3 tests PASS**.

可选：写个临时 main 跑一次真实 fetch 验证：

```bash
cargo run --example fetch_hn  # 后续 Task 不重要，跳过即可
```

- [ ] **Step 5: Commit**

```bash
git add .
git commit -m "feat(provider): implement HackerNewsSource with TDD

M2 Task 2.2: First concrete provider.
- parse_item: pure JSON → NewsItem
- filter_ai_titles: pure regex matching with word boundary
- async fetch: top 80 IDs → concurrent /item fetches → AI filter → take 10
- 3 unit tests with fixtures, all passing"
```

---

### Task 2.3: ArxivSource 实现 (TDD)

**Files:**
- Modify: `src-tauri/src/providers/arxiv.rs`
- Create: `src-tauri/tests/fixtures/arxiv_response.xml`
- Create: `src-tauri/tests/provider_arxiv_test.rs`

- [ ] **Step 1: 准备 fixture**

```bash
curl -s "http://export.arxiv.org/api/query?search_query=cat:cs.AI&sortBy=submittedDate&sortOrder=descending&max_results=20" \
  > src-tauri/tests/fixtures/arxiv_response.xml
test -s src-tauri/tests/fixtures/arxiv_response.xml && echo "OK"
```

- [ ] **Step 2: 写测试 `src-tauri/tests/provider_arxiv_test.rs`**

```rust
use news_widget_app_lib::providers::arxiv::parse_atom_feed;

#[test]
fn parse_atom_returns_at_least_5_papers() {
    let xml = include_str!("fixtures/arxiv_response.xml");
    let papers = parse_atom_feed(xml).expect("parse failed");
    assert!(papers.len() >= 5, "got {}", papers.len());
    let first = &papers[0];
    assert!(!first.title.is_empty());
    assert!(first.url.starts_with("http"));
    assert!(!first.external_id.is_empty(), "arxiv id required for dedup");
    assert!(first.summary.is_some());
}
```

- [ ] **Step 3: 实现 `src-tauri/src/providers/arxiv.rs`**

```rust
//! arXiv cs.AI provider via Atom XML API.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use quick_xml::events::Event;
use quick_xml::reader::Reader;

use crate::providers::{NewsItem, ProviderError, SourceProvider};

const API: &str = "http://export.arxiv.org/api/query?search_query=cat:cs.AI&sortBy=submittedDate&sortOrder=descending&max_results=20";

pub struct ArxivSource {
    client: reqwest::Client,
}

impl ArxivSource {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .expect("client"),
        }
    }
}

/// Pure parser. Extracts entries from Atom feed.
pub fn parse_atom_feed(xml: &str) -> Result<Vec<NewsItem>, ProviderError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut out: Vec<NewsItem> = Vec::new();
    let mut buf = Vec::new();

    let mut in_entry = false;
    let mut current_tag: Option<String> = None;
    let mut id = String::new();
    let mut title = String::new();
    let mut summary = String::new();
    let mut published = String::new();
    let mut pdf_link = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name == "entry" {
                    in_entry = true;
                    id.clear(); title.clear(); summary.clear(); published.clear(); pdf_link.clear();
                } else if in_entry {
                    current_tag = Some(name.clone());
                    if name == "link" {
                        // <link title="pdf" href="..."/>
                        let mut is_pdf = false;
                        let mut href = String::new();
                        for attr in e.attributes().flatten() {
                            let key = String::from_utf8_lossy(attr.key.as_ref()).to_string();
                            let val = attr.unescape_value().map(|s| s.to_string()).unwrap_or_default();
                            if key == "title" && val == "pdf" { is_pdf = true; }
                            if key == "href" { href = val; }
                        }
                        if is_pdf { pdf_link = href; }
                    }
                }
            }
            Ok(Event::Empty(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if in_entry && name == "link" {
                    let mut is_pdf = false;
                    let mut href = String::new();
                    for attr in e.attributes().flatten() {
                        let key = String::from_utf8_lossy(attr.key.as_ref()).to_string();
                        let val = attr.unescape_value().map(|s| s.to_string()).unwrap_or_default();
                        if key == "title" && val == "pdf" { is_pdf = true; }
                        if key == "href" { href = val; }
                    }
                    if is_pdf { pdf_link = href; }
                }
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name == "entry" && in_entry {
                    let external_id = id.rsplit('/').next().unwrap_or(&id).to_string();
                    let published_at: DateTime<Utc> = published
                        .parse()
                        .unwrap_or_else(|_| Utc::now());
                    let url = if !pdf_link.is_empty() { pdf_link.clone() } else { id.clone() };
                    out.push(NewsItem {
                        external_id,
                        title: title.trim().to_string(),
                        url,
                        summary: Some(summary.trim().chars().take(500).collect()),
                        published_at,
                    });
                    in_entry = false;
                }
                current_tag = None;
            }
            Ok(Event::Text(t)) => {
                if let Some(tag) = &current_tag {
                    let text = t.unescape().map(|s| s.to_string()).unwrap_or_default();
                    match tag.as_str() {
                        "id" => id.push_str(&text),
                        "title" => title.push_str(&text),
                        "summary" => summary.push_str(&text),
                        "published" => published.push_str(&text),
                        _ => {}
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(ProviderError::Parse(e.to_string())),
            _ => {}
        }
        buf.clear();
    }
    Ok(out)
}

#[async_trait]
impl SourceProvider for ArxivSource {
    fn id(&self) -> &'static str { "arxiv" }
    fn display_name(&self) -> &'static str { "arXiv cs.AI" }

    async fn fetch(&self, _config: &serde_json::Value) -> Result<Vec<NewsItem>, ProviderError> {
        let body = self.client.get(API).send().await?.text().await?;
        parse_atom_feed(&body)
    }
}
```

- [ ] **Step 4: 跑测试**

```bash
cargo test --test provider_arxiv_test
```

**Expected: PASS**。

- [ ] **Step 5: Commit**

```bash
git add .
git commit -m "feat(provider): implement ArxivSource via Atom XML

M2 Task 2.3: arXiv cs.AI provider.
- parse_atom_feed: pure quick-xml streaming parser
- async fetch: GET /api/query, parse, return NewsItem[]
- Test verifies ≥5 papers extracted from real fixture"
```

---

### Task 2.4: Kr36Source 实现 (TDD)

**Files:**
- Modify: `src-tauri/src/providers/kr36.rs`
- Create: `src-tauri/tests/fixtures/kr36_page.html` (从 spike 复制)
- Create: `src-tauri/tests/provider_kr36_test.rs`

- [ ] **Step 1: 准备 fixture**

```bash
cp scripts/fixtures/kr36_raw.html src-tauri/tests/fixtures/kr36_page.html
```

- [ ] **Step 2: 写测试**

```rust
//! src-tauri/tests/provider_kr36_test.rs
use news_widget_app_lib::providers::kr36::parse_page;

#[test]
fn parse_page_extracts_articles() {
    let html = include_str!("fixtures/kr36_page.html");
    let items = parse_page(html).expect("parse failed");
    assert!(items.len() >= 5, "got {}", items.len());
    for it in &items {
        assert!(!it.title.is_empty());
        assert!(it.url.starts_with("https://"));
        assert!(!it.external_id.is_empty());
    }
}
```

- [ ] **Step 3: 实现 `src-tauri/src/providers/kr36.rs`**

> **重要：** 这里的具体选择器路径取决于 M0 spike 的发现。Plan 给出**两种解析策略**（Next.js __NEXT_DATA__ 优先 + DOM fallback），实施时根据 M0 报告的 strategy 选择对应路径。

```rust
//! 36Kr AI channel provider.
//! Strategy A: parse Next.js __NEXT_DATA__ JSON (M0 spike confirmed working)
//! Strategy B: DOM selector fallback

use async_trait::async_trait;
use chrono::Utc;
use scraper::{Html, Selector};

use crate::providers::{NewsItem, ProviderError, SourceProvider};

const URL: &str = "https://36kr.com/information/AI";
const UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";

pub struct Kr36Source {
    client: reqwest::Client,
}

impl Kr36Source {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .user_agent(UA)
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .expect("client"),
        }
    }
}

pub fn parse_page(html: &str) -> Result<Vec<NewsItem>, ProviderError> {
    // Try __NEXT_DATA__ first
    if let Some(items) = parse_next_data(html) {
        if !items.is_empty() {
            return Ok(items);
        }
    }
    // Fallback to DOM
    parse_dom(html)
}

fn parse_next_data(html: &str) -> Option<Vec<NewsItem>> {
    let doc = Html::parse_document(html);
    let sel = Selector::parse(r#"script#__NEXT_DATA__"#).ok()?;
    let script = doc.select(&sel).next()?;
    let json_text: String = script.text().collect();
    let data: serde_json::Value = serde_json::from_str(&json_text).ok()?;
    let articles = walk_for_articles(&data, 0)?;

    let mut out = Vec::new();
    for a in articles.iter().take(20) {
        let id = a
            .get("itemId")
            .or_else(|| a.get("id"))
            .or_else(|| a.get("entityId"))
            .and_then(|v| v.as_str().map(String::from).or_else(|| v.as_i64().map(|n| n.to_string())))
            .unwrap_or_default();
        if id.is_empty() { continue; }
        let title = a.get("templateMaterial")
            .and_then(|t| t.get("widgetTitle"))
            .and_then(|v| v.as_str())
            .or_else(|| a.get("title").and_then(|v| v.as_str()))
            .unwrap_or("")
            .to_string();
        if title.is_empty() { continue; }
        let summary = a.get("templateMaterial")
            .and_then(|t| t.get("widgetContent"))
            .and_then(|v| v.as_str())
            .map(|s| s.chars().take(300).collect::<String>());
        let published_at = a.get("publishTime")
            .and_then(|v| v.as_i64())
            .and_then(|ms| chrono::DateTime::from_timestamp_millis(ms))
            .unwrap_or_else(Utc::now);
        out.push(NewsItem {
            external_id: id.clone(),
            title,
            url: format!("https://36kr.com/p/{}", id),
            summary,
            published_at,
        });
    }
    Some(out)
}

fn walk_for_articles(node: &serde_json::Value, depth: usize) -> Option<&Vec<serde_json::Value>> {
    if depth > 8 { return None; }
    if let Some(arr) = node.as_array() {
        if let Some(first) = arr.first() {
            if first.is_object() {
                let keys: Vec<&str> = first.as_object()?.keys().map(|s| s.as_str()).collect();
                if keys.contains(&"itemId") || keys.contains(&"templateMaterial") {
                    return Some(arr);
                }
            }
        }
    }
    if let Some(obj) = node.as_object() {
        for (_k, v) in obj {
            if let Some(found) = walk_for_articles(v, depth + 1) {
                return Some(found);
            }
        }
    }
    None
}

fn parse_dom(html: &str) -> Result<Vec<NewsItem>, ProviderError> {
    let doc = Html::parse_document(html);
    let candidates = [
        "div.information-flow-item",
        "div.article-item",
        "a[href^='/p/']",
    ];
    for css in candidates {
        let sel = Selector::parse(css).map_err(|e| ProviderError::Parse(format!("selector: {:?}", e)))?;
        let cards: Vec<_> = doc.select(&sel).collect();
        if cards.len() < 3 { continue; }
        let mut out = Vec::new();
        let title_sel = Selector::parse("a.article-item-title, h3, .title").unwrap();
        let link_sel = Selector::parse("a[href^='/p/']").unwrap();
        for card in cards.into_iter().take(20) {
            let link_el = card.select(&link_sel).next().or_else(|| card.select(&title_sel).next());
            let title_el = card.select(&title_sel).next().or(link_el);
            let (Some(link_el), Some(title_el)) = (link_el, title_el) else { continue };
            let href = link_el.value().attr("href").unwrap_or("");
            if href.is_empty() { continue; }
            let url = if href.starts_with("http") { href.to_string() } else { format!("https://36kr.com{}", href) };
            let external_id = url.rsplit('/').next().unwrap_or("").to_string();
            let title = title_el.text().collect::<String>().trim().to_string();
            if title.is_empty() { continue; }
            out.push(NewsItem {
                external_id,
                title,
                url,
                summary: None,
                published_at: Utc::now(),  // DOM 路径无确切时间
            });
        }
        if !out.is_empty() { return Ok(out); }
    }
    Err(ProviderError::Parse("no article cards found".into()))
}

#[async_trait]
impl SourceProvider for Kr36Source {
    fn id(&self) -> &'static str { "kr36" }
    fn display_name(&self) -> &'static str { "36氪 AI" }

    async fn fetch(&self, _config: &serde_json::Value) -> Result<Vec<NewsItem>, ProviderError> {
        let body = self.client.get(URL).send().await?.text().await?;
        parse_page(&body)
    }
}
```

- [ ] **Step 4: 跑测试**

```bash
cargo test --test provider_kr36_test
```

**If FAILED:** 看 M0 spike report 中 kr36 选用的策略和实际选择器，更新 `parse_dom` 的 candidates 数组或 `walk_for_articles` 的关键字段。

- [ ] **Step 5: Commit**

```bash
git add .
git commit -m "feat(provider): implement Kr36Source with NEXT_DATA + DOM fallback

M2 Task 2.4: 36kr AI channel provider.
- parse_next_data: walk JSON for article list, robust to schema changes
- parse_dom: multiple CSS selector candidates as fallback
- Test against real page fixture from M0 spike"
```

---

### Task 2.5: AIbaseSource 实现 (TDD)

**Files:**
- Modify: `src-tauri/src/providers/aibase.rs`
- Create: `src-tauri/tests/fixtures/aibase_page.html`
- Create: `src-tauri/tests/provider_aibase_test.rs`

- [ ] **Step 1-2: 准备 fixture + 测试**

```bash
cp scripts/fixtures/aibase_raw.html src-tauri/tests/fixtures/aibase_page.html
```

```rust
// src-tauri/tests/provider_aibase_test.rs
use news_widget_app_lib::providers::aibase::parse_page;

#[test]
fn parse_aibase_extracts_at_least_5() {
    let html = include_str!("fixtures/aibase_page.html");
    let items = parse_page(html).expect("parse failed");
    assert!(items.len() >= 5, "got {}", items.len());
    assert!(items.iter().all(|i| !i.title.is_empty() && i.url.starts_with("http")));
}
```

- [ ] **Step 3: 实现 `src-tauri/src/providers/aibase.rs`**

```rust
//! AIbase Daily provider.
//! Strategy: HTML scraping with multiple selector candidates per M0 spike.

use async_trait::async_trait;
use chrono::Utc;
use scraper::{Html, Selector};

use crate::providers::{NewsItem, ProviderError, SourceProvider};

const URL: &str = "https://news.aibase.com/daily";
const UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/120.0";

pub struct AIbaseSource {
    client: reqwest::Client,
}

impl AIbaseSource {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .user_agent(UA)
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .expect("client"),
        }
    }
}

pub fn parse_page(html: &str) -> Result<Vec<NewsItem>, ProviderError> {
    let doc = Html::parse_document(html);
    // 候选选择器，按 M0 spike 验证过的排序。实施时根据实际改顺序。
    let candidates = [
        "article.post-card",
        "div.article-item",
        "a[href*='/news/']",
        "li.list-item",
    ];
    for css in candidates {
        if let Ok(sel) = Selector::parse(css) {
            let nodes: Vec<_> = doc.select(&sel).collect();
            if nodes.len() < 3 { continue; }
            let mut out = Vec::new();
            for node in nodes.into_iter().take(20) {
                let link = if node.value().name() == "a" {
                    Some(node)
                } else {
                    let inner = Selector::parse("a").unwrap();
                    node.select(&inner).next()
                };
                let Some(link) = link else { continue };
                let href = link.value().attr("href").unwrap_or("");
                if href.is_empty() { continue; }
                let url = if href.starts_with("http") {
                    href.to_string()
                } else {
                    format!("https://news.aibase.com{}", href)
                };
                let title_sel = Selector::parse("h2, h3, .title, .post-title").unwrap();
                let title_el = node.select(&title_sel).next().or(Some(link));
                let title: String = title_el
                    .map(|e| e.text().collect::<String>().trim().to_string())
                    .unwrap_or_default();
                if title.len() < 6 { continue; }
                let external_id = url.trim_end_matches('/')
                    .rsplit('/').next().unwrap_or("").to_string();
                out.push(NewsItem {
                    external_id,
                    title,
                    url,
                    summary: None,
                    published_at: Utc::now(),
                });
            }
            if !out.is_empty() { return Ok(out); }
        }
    }
    Err(ProviderError::Parse("AIbase: no items matched any selector".into()))
}

#[async_trait]
impl SourceProvider for AIbaseSource {
    fn id(&self) -> &'static str { "aibase" }
    fn display_name(&self) -> &'static str { "AIbase Daily" }

    async fn fetch(&self, _config: &serde_json::Value) -> Result<Vec<NewsItem>, ProviderError> {
        let body = self.client.get(URL).send().await?.text().await?;
        parse_page(&body)
    }
}
```

- [ ] **Step 4-5: 测试 + Commit**

```bash
cargo test --test provider_aibase_test
git add .
git commit -m "feat(provider): implement AIbaseSource

M2 Task 2.5: AIbase Daily provider with cascading CSS selector candidates."
```

---

### Task 2.6: AiBotCnSource 实现 (TDD)

**Files:**
- Modify: `src-tauri/src/providers/aibotcn.rs`
- Create: `src-tauri/tests/fixtures/aibotcn_page.html` 或 `aibotcn_feed.xml`
- Create: `src-tauri/tests/provider_aibotcn_test.rs`

> **依赖 M0 spike**：根据 spike 报告，是 RSS 还是 HTML 路径。下面给两种实现的骨架，留下根据 spike 选择的路径。

- [ ] **Step 1-2: Fixture + 测试**

```bash
# 如果 spike 选了 RSS：
cp scripts/fixtures/aibotcn.json src-tauri/tests/fixtures/aibotcn_sample.json
# 同时 curl 一份 RSS XML 作 fixture：
curl -s "<RSS_URL_FROM_SPIKE>" > src-tauri/tests/fixtures/aibotcn_feed.xml
# 如果 spike 选了 HTML：
cp scripts/fixtures/aibotcn_raw.html src-tauri/tests/fixtures/aibotcn_page.html
```

```rust
// src-tauri/tests/provider_aibotcn_test.rs
use news_widget_app_lib::providers::aibotcn::parse_response;

#[test]
fn parse_aibotcn_extracts_at_least_5() {
    // 根据 spike 决策选其一：
    let body = include_str!("fixtures/aibotcn_feed.xml");  // 或 aibotcn_page.html
    let items = parse_response(body).expect("parse failed");
    assert!(items.len() >= 5);
}
```

- [ ] **Step 3: 实现 `src-tauri/src/providers/aibotcn.rs`**

```rust
//! ai-bot.cn provider.
//! Strategy per M0 spike: prefer RSS, fallback to HTML.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use scraper::{Html, Selector};

use crate::providers::{NewsItem, ProviderError, SourceProvider};

const RSS_URL: &str = "https://ai-bot.cn/feed/";  // 实际由 M0 spike 报告确认
const HTML_URL: &str = "https://ai-bot.cn/daily-ai-news/";

pub struct AiBotCnSource {
    client: reqwest::Client,
}

impl AiBotCnSource {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .expect("client"),
        }
    }
}

/// Decides RSS vs HTML based on response content.
pub fn parse_response(body: &str) -> Result<Vec<NewsItem>, ProviderError> {
    if body.contains("<rss") || body.contains("<feed") {
        parse_rss(body)
    } else {
        parse_html(body)
    }
}

fn parse_rss(xml: &str) -> Result<Vec<NewsItem>, ProviderError> {
    use quick_xml::events::Event;
    use quick_xml::reader::Reader;

    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut buf = Vec::new();
    let mut out: Vec<NewsItem> = Vec::new();
    let mut in_item = false;
    let mut tag: Option<String> = None;
    let mut title = String::new();
    let mut link = String::new();
    let mut pub_date = String::new();
    let mut description = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let n = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if n == "item" || n == "entry" {
                    in_item = true;
                    title.clear(); link.clear(); pub_date.clear(); description.clear();
                } else if in_item {
                    tag = Some(n);
                }
            }
            Ok(Event::Text(t)) => {
                if let Some(t_name) = &tag {
                    let txt = t.unescape().map(|s| s.to_string()).unwrap_or_default();
                    match t_name.as_str() {
                        "title" => title.push_str(&txt),
                        "link" => link.push_str(&txt),
                        "pubDate" | "published" => pub_date.push_str(&txt),
                        "description" | "summary" => description.push_str(&txt),
                        _ => {}
                    }
                }
            }
            Ok(Event::End(e)) => {
                let n = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if (n == "item" || n == "entry") && in_item {
                    let published_at = DateTime::parse_from_rfc2822(&pub_date)
                        .map(|d| d.with_timezone(&Utc))
                        .or_else(|_| pub_date.parse::<DateTime<Utc>>())
                        .unwrap_or_else(|_| Utc::now());
                    let external_id = link.clone();
                    if !title.is_empty() && !link.is_empty() {
                        out.push(NewsItem {
                            external_id,
                            title: title.trim().to_string(),
                            url: link.clone(),
                            summary: Some(description.chars().take(300).collect()),
                            published_at,
                        });
                    }
                    in_item = false;
                }
                tag = None;
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(ProviderError::Parse(e.to_string())),
            _ => {}
        }
        buf.clear();
    }
    Ok(out)
}

fn parse_html(html: &str) -> Result<Vec<NewsItem>, ProviderError> {
    let doc = Html::parse_document(html);
    for css in ["article", "div.post", "li.post-item", "a[href*='/daily-ai-news/']"] {
        let Ok(sel) = Selector::parse(css) else { continue };
        let nodes: Vec<_> = doc.select(&sel).collect();
        if nodes.len() < 3 { continue; }
        let mut out = Vec::new();
        let link_sel = Selector::parse("a").unwrap();
        let title_sel = Selector::parse("h2, h3, .entry-title").unwrap();
        for n in nodes.into_iter().take(20) {
            let link = if n.value().name() == "a" { Some(n) } else { n.select(&link_sel).next() };
            let Some(link) = link else { continue };
            let href = link.value().attr("href").unwrap_or("");
            if href.is_empty() { continue; }
            let url = if href.starts_with("http") { href.to_string() } else { format!("https://ai-bot.cn{}", href) };
            let title_el = n.select(&title_sel).next().or(Some(link));
            let title = title_el.map(|e| e.text().collect::<String>().trim().to_string()).unwrap_or_default();
            if title.is_empty() { continue; }
            let external_id = url.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string();
            out.push(NewsItem {
                external_id,
                title,
                url,
                summary: None,
                published_at: Utc::now(),
            });
        }
        if !out.is_empty() { return Ok(out); }
    }
    Err(ProviderError::Parse("ai-bot.cn: no matches".into()))
}

#[async_trait]
impl SourceProvider for AiBotCnSource {
    fn id(&self) -> &'static str { "aibotcn" }
    fn display_name(&self) -> &'static str { "AI 工具集" }

    async fn fetch(&self, _config: &serde_json::Value) -> Result<Vec<NewsItem>, ProviderError> {
        // 优先 RSS
        let resp = self.client.get(RSS_URL).send().await;
        if let Ok(r) = resp {
            if r.status().is_success() {
                let body = r.text().await?;
                if body.contains("<rss") || body.contains("<feed") {
                    if let Ok(items) = parse_rss(&body) {
                        if !items.is_empty() { return Ok(items); }
                    }
                }
            }
        }
        // Fallback: HTML
        let body = self.client.get(HTML_URL).send().await?.text().await?;
        parse_html(&body)
    }
}
```

- [ ] **Step 4-5: 测试 + Commit**

```bash
cargo test --test provider_aibotcn_test
git add .
git commit -m "feat(provider): implement AiBotCnSource (RSS preferred, HTML fallback)

M2 Task 2.6: ai-bot.cn provider per M0 spike outcome."
```

---

### Task 2.7: DB queries — insert_items + get_news (TDD)

**Files:**
- Modify: `src-tauri/src/db/queries.rs`
- Create: `src-tauri/tests/db_queries_test.rs`

- [ ] **Step 1: 写测试 `src-tauri/tests/db_queries_test.rs`**

```rust
use chrono::{TimeZone, Utc};
use news_widget_app_lib::db::{queries, Db};
use news_widget_app_lib::providers::NewsItem;
use std::path::PathBuf;
use uuid::Uuid;

fn temp_db() -> Db {
    let mut p = PathBuf::from(std::env::temp_dir());
    p.push(format!("nw-test-{}.sqlite", Uuid::new_v4()));
    Db::init(&p).unwrap()
}

fn sample_item(eid: &str, title: &str) -> NewsItem {
    NewsItem {
        external_id: eid.into(),
        title: title.into(),
        url: format!("https://example.com/{}", eid),
        summary: None,
        published_at: Utc.timestamp_opt(1_700_000_000, 0).single().unwrap(),
    }
}

#[test]
fn insert_items_dedupes_on_external_id() {
    let db = temp_db();
    let conn = db.0.lock().unwrap();
    let items = vec![
        sample_item("a", "First"),
        sample_item("b", "Second"),
        sample_item("a", "Duplicate"),  // 同 external_id 应跳过
    ];
    let inserted = queries::insert_items(&conn, "hackernews", &items).unwrap();
    assert_eq!(inserted, 2);

    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM news_items WHERE source_id='hackernews'", [], |r| r.get(0)
    ).unwrap();
    assert_eq!(count, 2);
}

#[test]
fn get_news_returns_descending_by_published() {
    let db = temp_db();
    let conn = db.0.lock().unwrap();
    let mut items = vec![
        sample_item("old", "Old"),
        sample_item("new", "New"),
    ];
    items[1].published_at = Utc.timestamp_opt(1_800_000_000, 0).single().unwrap();
    queries::insert_items(&conn, "hackernews", &items).unwrap();

    let got = queries::get_news(&conn, None, 10).unwrap();
    assert_eq!(got.len(), 2);
    assert_eq!(got[0].title, "New");
    assert_eq!(got[1].title, "Old");
}

#[test]
fn get_news_filters_by_source() {
    let db = temp_db();
    let conn = db.0.lock().unwrap();
    queries::insert_items(&conn, "hackernews", &[sample_item("hn1", "HN")]).unwrap();
    queries::insert_items(&conn, "arxiv", &[sample_item("ax1", "AX")]).unwrap();

    let got = queries::get_news(&conn, Some("arxiv"), 10).unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].title, "AX");
}
```

- [ ] **Step 2: 实现 `src-tauri/src/db/queries.rs`**

```rust
//! DB queries.

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};

use crate::providers::NewsItem;

#[derive(Debug, serde::Serialize, Clone)]
pub struct StoredNewsItem {
    pub id: i64,
    pub source_id: String,
    pub external_id: String,
    pub title: String,
    pub url: String,
    pub summary: Option<String>,
    pub published_at: i64,
    pub fetched_at: i64,
}

#[derive(Debug, serde::Serialize, Clone)]
pub struct SourceConfig {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub config_json: String,
    pub enabled: bool,
    pub refresh_interval_sec: i64,
    pub last_fetched_at: Option<i64>,
    pub last_error: Option<String>,
}

/// Insert items, returning count of NEW rows (duplicates ignored).
pub fn insert_items(conn: &Connection, source_id: &str, items: &[NewsItem]) -> rusqlite::Result<usize> {
    let now = Utc::now().timestamp();
    let mut stmt = conn.prepare(
        "INSERT OR IGNORE INTO news_items
         (source_id, external_id, title, url, summary, published_at, fetched_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?;
    let mut inserted = 0;
    for it in items {
        let n = stmt.execute(params![
            source_id,
            it.external_id,
            it.title,
            it.url,
            it.summary,
            it.published_at.timestamp(),
            now,
        ])?;
        inserted += n;
    }
    Ok(inserted)
}

/// Get latest news items, optionally filtered by source.
pub fn get_news(
    conn: &Connection,
    source_id: Option<&str>,
    limit: u32,
) -> rusqlite::Result<Vec<StoredNewsItem>> {
    let (sql, has_source) = if source_id.is_some() {
        ("SELECT id, source_id, external_id, title, url, summary, published_at, fetched_at
          FROM news_items WHERE source_id = ?1
          ORDER BY published_at DESC LIMIT ?2", true)
    } else {
        ("SELECT id, source_id, external_id, title, url, summary, published_at, fetched_at
          FROM news_items ORDER BY published_at DESC LIMIT ?1", false)
    };
    let mut stmt = conn.prepare(sql)?;
    let mapper = |row: &rusqlite::Row| -> rusqlite::Result<StoredNewsItem> {
        Ok(StoredNewsItem {
            id: row.get(0)?,
            source_id: row.get(1)?,
            external_id: row.get(2)?,
            title: row.get(3)?,
            url: row.get(4)?,
            summary: row.get(5)?,
            published_at: row.get(6)?,
            fetched_at: row.get(7)?,
        })
    };
    let rows = if has_source {
        stmt.query_map(params![source_id.unwrap(), limit as i64], mapper)?
            .collect::<Result<Vec<_>, _>>()?
    } else {
        stmt.query_map(params![limit as i64], mapper)?
            .collect::<Result<Vec<_>, _>>()?
    };
    Ok(rows)
}

pub fn get_sources(conn: &Connection) -> rusqlite::Result<Vec<SourceConfig>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, kind, config_json, enabled, refresh_interval_sec, last_fetched_at, last_error
         FROM sources ORDER BY id"
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(SourceConfig {
            id: row.get(0)?,
            name: row.get(1)?,
            kind: row.get(2)?,
            config_json: row.get::<_, Option<String>>(3)?.unwrap_or_else(|| "{}".into()),
            enabled: row.get::<_, i64>(4)? != 0,
            refresh_interval_sec: row.get(5)?,
            last_fetched_at: row.get(6)?,
            last_error: row.get(7)?,
        })
    })?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn update_source_status(
    conn: &Connection,
    source_id: &str,
    last_fetched_at: i64,
    last_error: Option<&str>,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE sources SET last_fetched_at = ?1, last_error = ?2 WHERE id = ?3",
        params![last_fetched_at, last_error, source_id],
    )?;
    Ok(())
}

pub fn update_source_config(
    conn: &Connection,
    source_id: &str,
    enabled: bool,
    refresh_interval_sec: i64,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE sources SET enabled = ?1, refresh_interval_sec = ?2 WHERE id = ?3",
        params![enabled as i64, refresh_interval_sec, source_id],
    )?;
    Ok(())
}
```

- [ ] **Step 3: 跑测试 + Commit**

```bash
cargo test --test db_queries_test
git add .
git commit -m "feat(db): queries for news + sources with TDD

M2 Task 2.7:
- insert_items: INSERT OR IGNORE for dedup, return new rows count
- get_news: order by published_at DESC, optional source filter
- get_sources / update_source_status / update_source_config
- 3 unit tests covering dedup, ordering, filter"
```

---

### Task 2.8: Scheduler with backoff (TDD)

**Files:**
- Create: `src-tauri/src/scheduler.rs`
- Create: `src-tauri/tests/scheduler_test.rs`
- Modify: `src-tauri/src/lib.rs` — 启动调度器

- [ ] **Step 1: 写测试（用 `tokio::time::pause` mock 时钟）**

```rust
// src-tauri/tests/scheduler_test.rs
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use news_widget_app_lib::providers::{NewsItem, ProviderError, SourceProvider};
use news_widget_app_lib::scheduler::{schedule_one, BackoffState};

struct CountingProvider {
    count: Arc<AtomicUsize>,
    fail_until: usize,  // 前 N 次返回 Err
}

#[async_trait]
impl SourceProvider for CountingProvider {
    fn id(&self) -> &'static str { "test" }
    fn display_name(&self) -> &'static str { "Test" }
    async fn fetch(&self, _: &serde_json::Value) -> Result<Vec<NewsItem>, ProviderError> {
        let n = self.count.fetch_add(1, Ordering::SeqCst);
        if n < self.fail_until {
            Err(ProviderError::Timeout)
        } else {
            Ok(vec![])
        }
    }
}

#[tokio::test(flavor = "current_thread", start_paused = true)]
async fn backoff_doubles_on_each_failure() {
    let mut state = BackoffState::default();
    assert_eq!(state.current(), Duration::from_secs(60));
    state.fail();
    assert_eq!(state.current(), Duration::from_secs(120));
    state.fail();
    assert_eq!(state.current(), Duration::from_secs(240));
    state.success();
    assert_eq!(state.current(), Duration::from_secs(60));
}

#[tokio::test(flavor = "current_thread", start_paused = true)]
async fn backoff_caps_at_30_min() {
    let mut state = BackoffState::default();
    for _ in 0..20 { state.fail(); }
    assert_eq!(state.current(), Duration::from_secs(1800));
}
```

- [ ] **Step 2: 实现 `src-tauri/src/scheduler.rs`**

```rust
//! 定时调度器：每个 source 一个独立 task，失败用指数退避。
//! Spec ref: section 6.3.

use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use tauri::{AppHandle, Emitter, Manager};

use crate::db::{queries, Db};
use crate::providers::{registry, SourceProvider};

#[derive(Debug, Clone)]
pub struct BackoffState {
    current: Duration,
}

impl Default for BackoffState {
    fn default() -> Self { Self { current: Duration::from_secs(60) } }
}

impl BackoffState {
    pub fn current(&self) -> Duration { self.current }
    pub fn fail(&mut self) {
        self.current = (self.current * 2).min(Duration::from_secs(1800));
    }
    pub fn success(&mut self) {
        self.current = Duration::from_secs(60);
    }
}

/// Spawn one source's loop. Owns a clone of AppHandle to emit events and access DB.
pub async fn schedule_one(
    app: AppHandle,
    provider: Arc<dyn SourceProvider>,
    config: serde_json::Value,
    refresh_interval_sec: u64,
) {
    let mut backoff = BackoffState::default();
    loop {
        let id = provider.id();
        let result = provider.fetch(&config).await;
        match result {
            Ok(items) => {
                let inserted = {
                    let db = app.state::<Db>();
                    let conn = db.0.lock().unwrap();
                    let n = queries::insert_items(&conn, id, &items_to_news(items)).unwrap_or(0);
                    queries::update_source_status(&conn, id, Utc::now().timestamp(), None).ok();
                    n
                };
                if inserted > 0 {
                    let _ = app.emit("news_updated", id);
                }
                backoff.success();
                tokio::time::sleep(Duration::from_secs(refresh_interval_sec)).await;
            }
            Err(e) => {
                let msg = e.to_string();
                tracing::warn!("source {} fetch failed: {}", id, msg);
                {
                    let db = app.state::<Db>();
                    let conn = db.0.lock().unwrap();
                    queries::update_source_status(&conn, id, Utc::now().timestamp(), Some(&msg)).ok();
                }
                let _ = app.emit("source_error", (id.to_string(), msg));
                tokio::time::sleep(backoff.current()).await;
                backoff.fail();
            }
        }
    }
}

fn items_to_news(items: Vec<crate::providers::NewsItem>) -> Vec<crate::providers::NewsItem> {
    items
}

/// Boot all enabled sources. Called once from setup hook.
pub fn start_all(app: AppHandle) {
    let db = app.state::<Db>();
    let sources = {
        let conn = db.0.lock().unwrap();
        queries::get_sources(&conn).unwrap_or_default()
    };
    let registry = registry();

    for src in sources {
        if !src.enabled { continue; }
        let Some(provider) = registry.get(src.id.as_str()).cloned() else { continue };
        let config: serde_json::Value = serde_json::from_str(&src.config_json).unwrap_or_default();
        let interval = src.refresh_interval_sec as u64;
        let app_clone = app.clone();
        tokio::spawn(async move {
            schedule_one(app_clone, provider, config, interval).await;
        });
    }
    tracing::info!("scheduler: spawned {} source loops", registry.len());
}
```

把 `scheduler` 加到 `src-tauri/src/lib.rs`：

```rust
pub mod scheduler;
```

并在 setup hook 末尾调用：

```rust
scheduler::start_all(app.handle().clone());
```

- [ ] **Step 3: 跑测试 + dev 验证**

```bash
cargo test --test scheduler_test
pnpm tauri dev
# 等 30 秒后查 DB 应该有数据
sqlite3 "$HOME/Library/Application Support/com.zhangapple.news-widget/news.sqlite" \
  "SELECT source_id, COUNT(*) FROM news_items GROUP BY source_id;"
```

**Expected:** 至少 HN/arXiv 应该有 ≥ 5 条记录。其他源看 M0 验证情况。

- [ ] **Step 4: Commit + tag M2**

```bash
git add .
git commit -m "feat(scheduler): per-source loop with exponential backoff

M2 Task 2.8: Final piece of the data pipeline.
- BackoffState: 60s → 120s → ... cap at 30min
- schedule_one: fetch → DB insert → emit 'news_updated' or 'source_error'
- start_all: spawn one tokio task per enabled source
- 2 unit tests for backoff invariants (paused tokio clock)"
git tag m2-complete
```

---

## M2 完成验收

- [ ] 5 个 provider 都有单测且全绿（fixture 来自 M0 spike）
- [ ] DB queries 测试覆盖去重 + 排序 + 过滤
- [ ] Scheduler 退避测试覆盖
- [ ] `pnpm tauri dev` 启动后 30 秒内，DB 有真实数据
- [ ] 控制台见到 `news_updated` event 日志
- [ ] git tag `m2-complete`

**通过后**：M3 开始堆前端。


# M2-后续 待展开

> **占位**：M3 (前端基础) / M4 (动画 + 设置) / M5 (错误处理) / M6 (打包 + CI)。下一次 edit 追加。
