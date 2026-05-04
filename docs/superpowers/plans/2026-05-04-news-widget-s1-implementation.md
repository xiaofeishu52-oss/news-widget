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


# M3 · 前端基础（列表 + 刷新 + 点击）

**目标**：DB 里的新闻能在窗口里显示出来。点击标题用系统浏览器打开。手动刷新按钮可用。还**没**动画、**没**设置面板，样式只是基础深空底 + 卡片轮廓。

**预计耗时**：4-6 小时

---

### Task 3.1: Tauri Commands (IPC handlers)

**Files:**
- Create: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs` — register handlers

- [ ] **Step 1: 写 `src-tauri/src/commands.rs`**

```rust
//! Tauri IPC commands. Spec ref: section 7.

use tauri::{AppHandle, Emitter, Manager, State};

use crate::db::{queries, queries::SourceConfig, queries::StoredNewsItem, Db};
use crate::providers::registry;

#[tauri::command]
pub fn get_news(
    db: State<Db>,
    source_id: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<StoredNewsItem>, String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    queries::get_news(&conn, source_id.as_deref(), limit.unwrap_or(50))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_sources(db: State<Db>) -> Result<Vec<SourceConfig>, String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    queries::get_sources(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_source(
    db: State<Db>,
    id: String,
    enabled: bool,
    refresh_interval_sec: i64,
) -> Result<(), String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    queries::update_source_config(&conn, &id, enabled, refresh_interval_sec)
        .map_err(|e| e.to_string())
}

#[derive(serde::Serialize)]
pub struct RefreshResult {
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
}

#[tauri::command]
pub async fn refresh_all(app: AppHandle) -> Result<RefreshResult, String> {
    use chrono::Utc;
    use futures_util::future::join_all;

    let sources = {
        let db = app.state::<Db>();
        let conn = db.0.lock().map_err(|e| e.to_string())?;
        queries::get_sources(&conn).map_err(|e| e.to_string())?
    };
    let registry = registry();
    let total = sources.iter().filter(|s| s.enabled).count();

    let _ = app.emit("refresh_progress", (0_usize, total));

    let mut tasks = Vec::new();
    for src in sources.into_iter().filter(|s| s.enabled) {
        let Some(provider) = registry.get(src.id.as_str()).cloned() else { continue };
        let config: serde_json::Value = serde_json::from_str(&src.config_json).unwrap_or_default();
        tasks.push(async move {
            let result = provider.fetch(&config).await;
            (src.id, result)
        });
    }
    let results = join_all(tasks).await;

    let mut succeeded = 0;
    let mut failed = 0;
    for (i, (id, result)) in results.into_iter().enumerate() {
        match result {
            Ok(items) => {
                let db = app.state::<Db>();
                let conn = db.0.lock().map_err(|e| e.to_string())?;
                let inserted = queries::insert_items(&conn, &id, &items).unwrap_or(0);
                queries::update_source_status(&conn, &id, Utc::now().timestamp(), None).ok();
                if inserted > 0 {
                    let _ = app.emit("news_updated", &id);
                }
                succeeded += 1;
            }
            Err(e) => {
                let msg = e.to_string();
                let db = app.state::<Db>();
                let conn = db.0.lock().map_err(|e| e.to_string())?;
                queries::update_source_status(&conn, &id, Utc::now().timestamp(), Some(&msg)).ok();
                let _ = app.emit("source_error", (id, msg));
                failed += 1;
            }
        }
        let _ = app.emit("refresh_progress", (i + 1, total));
    }

    Ok(RefreshResult { total, succeeded, failed })
}

#[tauri::command]
pub fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_url(&url, None::<&str>).map_err(|e| e.to_string())
}
```

- [ ] **Step 2: 注册 handlers 到 `lib.rs`**

修改 `src-tauri/src/lib.rs`：

```rust
pub mod commands;
// ...

.invoke_handler(tauri::generate_handler![
    commands::get_news,
    commands::get_sources,
    commands::update_source,
    commands::refresh_all,
    commands::open_url,
])
```

- [ ] **Step 3: 跑 dev 一次确认 IPC 不崩**

```bash
pnpm tauri dev
```

打开 DevTools (Tauri 默认快捷键 `Option+Cmd+I`)，控制台手动调：

```js
await window.__TAURI__.core.invoke('get_news', { limit: 5 })
```

**Expected:** 返回 NewsItem 数组（如果调度器已经跑过几轮，应该有数据）。

- [ ] **Step 4: Commit**

```bash
git add .
git commit -m "feat(commands): wire Tauri IPC handlers

M3 Task 3.1: Frontend can now talk to Rust core.
- commands::get_news / get_sources / update_source / refresh_all / open_url
- refresh_all uses join_all for concurrent fetches across enabled sources
- emits news_updated / source_error / refresh_progress for live UI updates"
```

---

### Task 3.2: 前端 IPC 客户端 + Zustand Store

**Files:**
- Create: `src/lib/tauri.ts`
- Create: `src/lib/format.ts`
- Create: `src/store.ts`
- Create: `src/types.ts`

- [ ] **Step 1: 写 `src/types.ts`**

```typescript
export interface NewsItem {
  id: number;
  source_id: string;
  external_id: string;
  title: string;
  url: string;
  summary: string | null;
  published_at: number;  // Unix seconds
  fetched_at: number;
}

export interface SourceConfig {
  id: string;
  name: string;
  kind: string;
  config_json: string;
  enabled: boolean;
  refresh_interval_sec: number;
  last_fetched_at: number | null;
  last_error: string | null;
}

export interface RefreshResult {
  total: number;
  succeeded: number;
  failed: number;
}

export type SourceId = 'hackernews' | 'arxiv' | 'kr36' | 'aibase' | 'aibotcn';
```

- [ ] **Step 2: 写 `src/lib/tauri.ts`（IPC 封装）**

```typescript
import { invoke } from '@tauri-apps/api/core';
import { listen, UnlistenFn } from '@tauri-apps/api/event';
import type { NewsItem, SourceConfig, RefreshResult } from '../types';

export const api = {
  getNews: (sourceId?: string, limit = 50) =>
    invoke<NewsItem[]>('get_news', { sourceId, limit }),
  getSources: () => invoke<SourceConfig[]>('get_sources'),
  updateSource: (id: string, enabled: boolean, refresh_interval_sec: number) =>
    invoke<void>('update_source', { id, enabled, refreshIntervalSec: refresh_interval_sec }),
  refreshAll: () => invoke<RefreshResult>('refresh_all'),
  openUrl: (url: string) => invoke<void>('open_url', { url }),
};

export const events = {
  onNewsUpdated: (cb: (sourceId: string) => void): Promise<UnlistenFn> =>
    listen<string>('news_updated', (e) => cb(e.payload)),
  onSourceError: (cb: (sourceId: string, error: string) => void): Promise<UnlistenFn> =>
    listen<[string, string]>('source_error', (e) => cb(e.payload[0], e.payload[1])),
  onRefreshProgress: (cb: (completed: number, total: number) => void): Promise<UnlistenFn> =>
    listen<[number, number]>('refresh_progress', (e) => cb(e.payload[0], e.payload[1])),
};
```

- [ ] **Step 3: 写 `src/lib/format.ts`（时间格式化）**

```typescript
export function relativeTime(unixSec: number, now = Date.now()): string {
  const diff = Math.max(0, now / 1000 - unixSec);
  if (diff < 60) return '刚刚';
  if (diff < 3600) return `${Math.floor(diff / 60)} 分钟前`;
  if (diff < 86400) return `${Math.floor(diff / 3600)} 小时前`;
  return `${Math.floor(diff / 86400)} 天前`;
}

export const SOURCE_BADGE_CLASS: Record<string, string> = {
  hackernews: 'text-source-hn',
  arxiv: 'text-source-arxiv',
  kr36: 'text-source-kr36',
  aibase: 'text-source-aibase',
  aibotcn: 'text-source-aibotcn',
};
```

- [ ] **Step 4: 写 `src/store.ts`（Zustand）**

```typescript
import { create } from 'zustand';
import type { NewsItem, SourceConfig } from './types';
import { api } from './lib/tauri';

interface State {
  items: NewsItem[];
  sources: SourceConfig[];
  selectedSource: string | 'all';
  isRefreshing: boolean;
  refreshProgress: { completed: number; total: number } | null;
  errors: Record<string, string>;
  lastUpdated: number | null;  // Unix seconds

  loadNews: () => Promise<void>;
  loadSources: () => Promise<void>;
  refreshAll: () => Promise<void>;
  setSelectedSource: (id: string | 'all') => void;
  setError: (sourceId: string, error: string) => void;
  clearError: (sourceId: string) => void;
  setRefreshProgress: (completed: number, total: number) => void;
}

export const useStore = create<State>((set, get) => ({
  items: [],
  sources: [],
  selectedSource: 'all',
  isRefreshing: false,
  refreshProgress: null,
  errors: {},
  lastUpdated: null,

  loadNews: async () => {
    const { selectedSource } = get();
    const items = await api.getNews(
      selectedSource === 'all' ? undefined : selectedSource,
      50,
    );
    set({ items, lastUpdated: Math.floor(Date.now() / 1000) });
  },
  loadSources: async () => {
    const sources = await api.getSources();
    set({ sources });
  },
  refreshAll: async () => {
    set({ isRefreshing: true, refreshProgress: { completed: 0, total: 0 } });
    try {
      await api.refreshAll();
      await get().loadNews();
      await get().loadSources();
    } finally {
      set({ isRefreshing: false, refreshProgress: null });
    }
  },
  setSelectedSource: (id) => {
    set({ selectedSource: id });
    get().loadNews();
  },
  setError: (sourceId, error) =>
    set((s) => ({ errors: { ...s.errors, [sourceId]: error } })),
  clearError: (sourceId) =>
    set((s) => {
      const { [sourceId]: _, ...rest } = s.errors;
      return { errors: rest };
    }),
  setRefreshProgress: (completed, total) =>
    set({ refreshProgress: { completed, total } }),
}));
```

- [ ] **Step 5: Commit**

```bash
git add .
git commit -m "feat(frontend): add IPC client + Zustand store + types

M3 Task 3.2: State management foundation.
- types.ts: NewsItem, SourceConfig, RefreshResult mirror Rust
- lib/tauri.ts: typed wrappers around invoke + listen
- lib/format.ts: relativeTime + source badge color map
- store.ts: actions for loadNews, refreshAll, source selection, errors"
```

---

### Task 3.3: NewsCard + NewsList 组件

**Files:**
- Create: `src/components/NewsCard.tsx`
- Create: `src/components/NewsList.tsx`

- [ ] **Step 1: 写 `src/components/NewsCard.tsx`**

```tsx
import { clsx } from 'clsx';
import type { NewsItem } from '../types';
import { relativeTime, SOURCE_BADGE_CLASS } from '../lib/format';
import { api } from '../lib/tauri';

interface Props {
  item: NewsItem;
  now: number;  // 提升到 list 层每分钟 tick，避免每张卡片各自 setInterval
}

export function NewsCard({ item, now }: Props) {
  const onClick = (e: React.MouseEvent) => {
    e.preventDefault();
    api.openUrl(item.url).catch(console.error);
  };
  return (
    <a
      href={item.url}
      onClick={onClick}
      className={clsx(
        'block backdrop-blur-xl bg-bg-surface',
        'border border-subtle rounded-2xl p-3',
        'shadow-[0_20px_60px_-15px_rgba(0,0,0,0.5),inset_0_0_0_1px_rgba(255,255,255,0.02)]',
        'hover:bg-bg-surface-hover hover:-translate-y-0.5',
        'hover:shadow-[0_30px_80px_-20px_rgba(0,0,0,0.6)]',
        'transition-all duration-300 ease-out-expo cursor-pointer',
        'no-underline',
      )}
    >
      <div className="flex items-center gap-2 mb-1.5">
        <span className={clsx(
          'text-[10px] uppercase tracking-wider font-mono',
          SOURCE_BADGE_CLASS[item.source_id] ?? 'text-text-tertiary',
        )}>
          {sourceLabel(item.source_id)}
        </span>
        <span className="text-[10px] text-text-tertiary font-mono">
          {relativeTime(item.published_at, now)}
        </span>
      </div>
      <h3 className="text-[13px] leading-relaxed text-text-primary font-medium line-clamp-3">
        {item.title}
      </h3>
    </a>
  );
}

function sourceLabel(id: string): string {
  switch (id) {
    case 'hackernews': return 'HN';
    case 'arxiv': return 'arXiv';
    case 'kr36': return '36氪';
    case 'aibase': return 'AIbase';
    case 'aibotcn': return 'ai-bot';
    default: return id;
  }
}
```

注意：`line-clamp-3` 需要 Tailwind 内置 plugin（Tailwind 3.3+ 默认包含）。

- [ ] **Step 2: 写 `src/components/NewsList.tsx`**

```tsx
import { useEffect, useState } from 'react';
import { useStore } from '../store';
import { NewsCard } from './NewsCard';

export function NewsList() {
  const items = useStore((s) => s.items);
  const [now, setNow] = useState(Date.now());

  // 每 60 秒更新一次"相对时间"基准
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 60_000);
    return () => clearInterval(t);
  }, []);

  if (items.length === 0) {
    return (
      <div className="flex items-center justify-center h-full text-text-tertiary text-sm">
        暂无新闻 · 等待首次抓取...
      </div>
    );
  }

  return (
    <ul className="flex flex-col gap-2 px-3 pb-3 overflow-y-auto h-full no-scrollbar">
      {items.map((item) => (
        <li key={item.id}>
          <NewsCard item={item} now={now} />
        </li>
      ))}
    </ul>
  );
}
```

加 `no-scrollbar` utility：在 `src/index.css` 末尾追加：

```css
@layer utilities {
  .no-scrollbar {
    scrollbar-width: none;
    -ms-overflow-style: none;
  }
  .no-scrollbar::-webkit-scrollbar { display: none; }
}
```

- [ ] **Step 3: Commit**

```bash
git add .
git commit -m "feat(ui): NewsCard with hover lift + NewsList with relative time"
```

---

### Task 3.4: TitleBar + RefreshButton

**Files:**
- Create: `src/components/TitleBar.tsx`
- Create: `src/components/RefreshButton.tsx`

- [ ] **Step 1: 写 `src/components/RefreshButton.tsx`**

```tsx
import { clsx } from 'clsx';
import { useStore } from '../store';

export function RefreshButton() {
  const isRefreshing = useStore((s) => s.isRefreshing);
  const refresh = useStore((s) => s.refreshAll);
  return (
    <button
      onClick={refresh}
      disabled={isRefreshing}
      className={clsx(
        'w-7 h-7 rounded-full flex items-center justify-center',
        'bg-bg-surface hover:bg-bg-surface-hover',
        'border border-subtle',
        'text-text-secondary hover:text-accent-cyan',
        'transition-colors duration-200',
        isRefreshing && 'animate-spin',
      )}
      aria-label="刷新"
      title="刷新所有源"
    >
      <RefreshIcon />
    </button>
  );
}

function RefreshIcon() {
  return (
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      <path d="M3 12a9 9 0 0 1 15-6.7L21 8" />
      <path d="M21 3v5h-5" />
      <path d="M21 12a9 9 0 0 1-15 6.7L3 16" />
      <path d="M3 21v-5h5" />
    </svg>
  );
}
```

- [ ] **Step 2: 写 `src/components/TitleBar.tsx`**

```tsx
import { RefreshButton } from './RefreshButton';

interface Props {
  onSettings: () => void;
}

export function TitleBar({ onSettings }: Props) {
  return (
    <header
      className="flex items-center justify-between px-3 py-2 select-none"
      data-tauri-drag-region   // 标记此区域可拖动整个窗口
    >
      <div className="flex items-center gap-2">
        <div className="w-2 h-2 rounded-full bg-accent-cyan/70" />
        <span className="text-[11px] uppercase tracking-wider font-mono text-text-secondary">
          AI Pulse
        </span>
      </div>
      <div className="flex items-center gap-1.5">
        <RefreshButton />
        <button
          onClick={onSettings}
          className="w-7 h-7 rounded-full flex items-center justify-center bg-bg-surface hover:bg-bg-surface-hover border border-subtle text-text-secondary hover:text-text-primary transition-colors"
          aria-label="设置"
          title="设置"
        >
          <GearIcon />
        </button>
      </div>
    </header>
  );
}

function GearIcon() {
  return (
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      <circle cx="12" cy="12" r="3" />
      <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" />
    </svg>
  );
}
```

注意：`data-tauri-drag-region` 是 Tauri 内置 attribute，标记此元素拖拽时移动整个窗口。

- [ ] **Step 3: Commit**

```bash
git add .
git commit -m "feat(ui): TitleBar (drag region) + RefreshButton with spin state"
```

---

### Task 3.5: SourceTabs (源过滤)

**Files:**
- Create: `src/components/SourceTabs.tsx`

- [ ] **Step 1: 写 `src/components/SourceTabs.tsx`**

```tsx
import { clsx } from 'clsx';
import { useStore } from '../store';

const TABS = [
  { id: 'all',        label: '全部' },
  { id: 'hackernews', label: 'HN' },
  { id: 'arxiv',      label: 'arXiv' },
  { id: 'kr36',       label: '36氪' },
  { id: 'aibase',     label: 'AIbase' },
  { id: 'aibotcn',    label: 'ai-bot' },
] as const;

export function SourceTabs() {
  const selected = useStore((s) => s.selectedSource);
  const setSelected = useStore((s) => s.setSelectedSource);
  return (
    <nav className="flex gap-1 px-3 py-2 overflow-x-auto no-scrollbar select-none">
      {TABS.map((tab) => (
        <button
          key={tab.id}
          onClick={() => setSelected(tab.id)}
          className={clsx(
            'px-2.5 py-1 text-[11px] rounded-full font-mono whitespace-nowrap',
            'border transition-all duration-200',
            selected === tab.id
              ? 'bg-accent-cyan/10 border-accent-cyan/40 text-accent-cyan'
              : 'bg-bg-surface border-subtle text-text-secondary hover:bg-bg-surface-hover',
          )}
        >
          {tab.label}
        </button>
      ))}
    </nav>
  );
}
```

- [ ] **Step 2: Commit**

```bash
git add .
git commit -m "feat(ui): SourceTabs filter row"
```

---

### Task 3.6: 拼装 App + 验收

**Files:**
- Modify: `src/App.tsx`
- Modify: `src/main.tsx`

- [ ] **Step 1: 改写 `src/App.tsx`**

```tsx
import { useEffect, useState } from 'react';
import { useStore } from './store';
import { events } from './lib/tauri';
import { TitleBar } from './components/TitleBar';
import { SourceTabs } from './components/SourceTabs';
import { NewsList } from './components/NewsList';

export default function App() {
  const loadNews = useStore((s) => s.loadNews);
  const loadSources = useStore((s) => s.loadSources);
  const [showSettings, setShowSettings] = useState(false);

  useEffect(() => {
    loadSources();
    loadNews();

    const unsubs: Promise<() => void>[] = [];
    unsubs.push(events.onNewsUpdated(() => loadNews()));
    unsubs.push(events.onSourceError((sid, msg) => {
      console.warn(`[source ${sid}] ${msg}`);
      useStore.getState().setError(sid, msg);
    }));
    unsubs.push(events.onRefreshProgress((c, t) =>
      useStore.getState().setRefreshProgress(c, t)
    ));

    return () => {
      unsubs.forEach(p => p.then(f => f()));
    };
  }, [loadNews, loadSources]);

  return (
    <div className="h-full flex flex-col bg-bg-primary/60 backdrop-blur-3xl rounded-2xl border border-subtle overflow-hidden">
      <TitleBar onSettings={() => setShowSettings(true)} />
      <SourceTabs />
      <div className="flex-1 min-h-0">
        <NewsList />
      </div>
      {/* SettingsPanel + StatusBar 在 M4 加 */}
    </div>
  );
}
```

注意：根容器用 `bg-bg-primary/60 backdrop-blur-3xl` 实现毛玻璃外壳。`rounded-2xl` 让窗口看起来圆角（配合 `tauri.conf.json` 的 `transparent: true`）。

- [ ] **Step 2: 检查 `src/main.tsx`**

确认它 import 了 `App` 和 `index.css`：

```tsx
import React from 'react';
import ReactDOM from 'react-dom/client';
import App from './App';
import './index.css';

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
```

- [ ] **Step 3: 跑 dev 验收**

```bash
pnpm tauri dev
```

**预期：**
1. 窗口右上角，深空底，毛玻璃感
2. 顶部有 "AI Pulse" 标题 + 刷新按钮 + 设置齿轮
3. 中间是源 tabs：[全部] [HN] [arXiv] [36氪] [AIbase] [ai-bot]
4. 下方是新闻卡片列表（如果调度器跑过几轮，应该有数据；否则显示"暂无新闻 · 等待首次抓取..."）
5. 点刷新按钮，按钮自旋；几秒后列表更新
6. 点击任一新闻卡片 → 系统浏览器打开原文
7. 点 tab 切换源，列表对应过滤

- [ ] **Step 4: M3 完成 commit + tag**

```bash
git add .
git commit -m "feat(ui): wire all components in App with frosted glass shell

M3 complete: news widget is now end-to-end functional.
- App mounts, loads sources + news, subscribes to all 3 events
- Layout: TitleBar (drag) → SourceTabs → NewsList
- Click card → system browser via openUrl IPC
- Refresh button triggers refresh_all + UI re-render"
git tag m3-complete
```

---

## M3 完成验收

- [ ] 窗口启动后能看到新闻卡片（或"暂无新闻"提示）
- [ ] 点刷新按钮，按钮旋转，刷新完成后列表更新
- [ ] 点新闻卡片，系统浏览器打开原文
- [ ] 切源 tabs，列表对应过滤
- [ ] 控制台无错误
- [ ] git tag `m3-complete`

**通过后** 进入 M4：动画 + 设置面板 + 状态栏。

---

# M4 · 动画 + 设置面板 + 状态栏

**目标**：把刷新动画做出来（卡片 stagger 入场）；设置面板能改源开关、刷新频率、窗口位置、开机自启；状态栏显示"5 源 · 最后更新 N 分钟前"，错误源亮红点。

**预计耗时**：4-6 小时

---

### Task 4.1: 卡片 stagger 入场动画

**Files:**
- Modify: `src/components/NewsList.tsx`

- [ ] **Step 1: 改写 `NewsList.tsx` 用 framer-motion**

```tsx
import { useEffect, useState } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { useStore } from '../store';
import { NewsCard } from './NewsCard';

const containerVariants = {
  hidden: { transition: { staggerChildren: 0.04, staggerDirection: -1 } },
  show:   { transition: { staggerChildren: 0.04, delayChildren: 0.05 } },
};

const itemVariants = {
  hidden: { opacity: 0, y: 16, filter: 'blur(4px)' },
  show:   {
    opacity: 1,
    y: 0,
    filter: 'blur(0px)',
    transition: { duration: 0.4, ease: [0.16, 1, 0.3, 1] },
  },
};

export function NewsList() {
  const items = useStore((s) => s.items);
  const isRefreshing = useStore((s) => s.isRefreshing);
  const [now, setNow] = useState(Date.now());

  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 60_000);
    return () => clearInterval(t);
  }, []);

  if (items.length === 0) {
    return (
      <div className="flex items-center justify-center h-full text-text-tertiary text-sm">
        {isRefreshing ? '正在抓取最新内容...' : '暂无新闻 · 等待首次抓取...'}
      </div>
    );
  }

  return (
    <motion.ul
      variants={containerVariants}
      initial="hidden"
      animate="show"
      key={items.length + (items[0]?.id ?? 0)}  // 列表重渲染时重跑动画
      className="flex flex-col gap-2 px-3 pb-3 overflow-y-auto h-full no-scrollbar"
    >
      <AnimatePresence>
        {items.map((item) => (
          <motion.li key={item.id} variants={itemVariants} layout>
            <NewsCard item={item} now={now} />
          </motion.li>
        ))}
      </AnimatePresence>
    </motion.ul>
  );
}
```

**关键点**：
- `key={items.length + items[0]?.id}` 让刷新后列表 key 变化 → AnimatePresence 触发整组重新入场
- `staggerChildren: 0.04` 每张卡片间隔 40ms 入场
- `filter: blur(4px)` 加柔和模糊感（immersive 风格特征）

- [ ] **Step 2: 跑 dev 验收**

```bash
pnpm tauri dev
```

点刷新按钮，应看到卡片**依次淡入**（不是一起出现）。

- [ ] **Step 3: Commit**

```bash
git add .
git commit -m "feat(motion): cards stagger in on refresh with blur fade

M4 Task 4.1: framer-motion entrance animation per spec section 10.
- containerVariants: 40ms staggerChildren
- itemVariants: opacity + y + blur with cubic-bezier(0.16,1,0.3,1)
- Key re-bumps on list change to retrigger animation"
```

---

### Task 4.2: StatusBar（最后更新 + 源状态指示灯）

**Files:**
- Create: `src/components/StatusBar.tsx`
- Modify: `src/App.tsx` — 加 StatusBar

- [ ] **Step 1: 写 `src/components/StatusBar.tsx`**

```tsx
import { useEffect, useState } from 'react';
import { clsx } from 'clsx';
import { useStore } from '../store';
import { relativeTime } from '../lib/format';

export function StatusBar() {
  const sources = useStore((s) => s.sources);
  const errors = useStore((s) => s.errors);
  const lastUpdated = useStore((s) => s.lastUpdated);
  const refreshProgress = useStore((s) => s.refreshProgress);
  const [now, setNow] = useState(Date.now());

  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 30_000);
    return () => clearInterval(t);
  }, []);

  const enabledCount = sources.filter((s) => s.enabled).length;
  const errorCount = Object.keys(errors).length;
  const okCount = enabledCount - errorCount;

  return (
    <footer className="flex items-center justify-between px-3 py-1.5 border-t border-subtle text-[10px] font-mono text-text-tertiary select-none">
      <div className="flex items-center gap-1.5">
        {sources.map((src) => {
          const hasError = !!errors[src.id];
          if (!src.enabled) return null;
          return (
            <span
              key={src.id}
              title={hasError ? `${src.name}: ${errors[src.id]}` : `${src.name} 正常`}
              className={clsx(
                'w-1.5 h-1.5 rounded-full',
                hasError ? 'bg-source-arxiv' : 'bg-source-kr36',
              )}
            />
          );
        })}
        <span className="ml-1">
          {refreshProgress
            ? `正在刷新 ${refreshProgress.completed}/${refreshProgress.total}`
            : `${okCount}/${enabledCount} 正常`}
        </span>
      </div>
      <div>
        {lastUpdated ? `更新于 ${relativeTime(lastUpdated, now)}` : '尚未更新'}
      </div>
    </footer>
  );
}
```

- [ ] **Step 2: 把 StatusBar 加到 App**

修改 `src/App.tsx` 的 JSX：

```tsx
<div className="h-full flex flex-col bg-bg-primary/60 backdrop-blur-3xl rounded-2xl border border-subtle overflow-hidden">
  <TitleBar onSettings={() => setShowSettings(true)} />
  <SourceTabs />
  <div className="flex-1 min-h-0">
    <NewsList />
  </div>
  <StatusBar />
</div>
```

- [ ] **Step 3: Commit**

```bash
git add .
git commit -m "feat(ui): StatusBar with source dots + last-updated relative time"
```

---

### Task 4.3: SettingsPanel — 源开关 + 频率

**Files:**
- Create: `src/components/SettingsPanel.tsx`
- Modify: `src/App.tsx`

- [ ] **Step 1: 写 `src/components/SettingsPanel.tsx`**

```tsx
import { useEffect, useState } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { useStore } from '../store';
import { api } from '../lib/tauri';
import type { SourceConfig } from '../types';

interface Props {
  open: boolean;
  onClose: () => void;
}

const FREQ_OPTIONS = [
  { value: 600,   label: '10 分钟' },
  { value: 1800,  label: '30 分钟' },
  { value: 3600,  label: '1 小时' },
  { value: 7200,  label: '2 小时' },
  { value: 21600, label: '6 小时' },
  { value: 86400, label: '1 天' },
];

export function SettingsPanel({ open, onClose }: Props) {
  const sources = useStore((s) => s.sources);
  const loadSources = useStore((s) => s.loadSources);
  const [draft, setDraft] = useState<SourceConfig[]>([]);

  useEffect(() => {
    if (open) setDraft(sources);
  }, [open, sources]);

  const updateLocal = (id: string, patch: Partial<SourceConfig>) => {
    setDraft((d) => d.map((s) => (s.id === id ? { ...s, ...patch } : s)));
  };

  const save = async () => {
    for (const s of draft) {
      const orig = sources.find((o) => o.id === s.id);
      if (!orig) continue;
      if (orig.enabled !== s.enabled || orig.refresh_interval_sec !== s.refresh_interval_sec) {
        await api.updateSource(s.id, s.enabled, s.refresh_interval_sec);
      }
    }
    await loadSources();
    onClose();
  };

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          className="absolute inset-0 z-10 bg-bg-primary/85 backdrop-blur-2xl flex flex-col"
        >
          <header className="flex items-center justify-between px-3 py-2 border-b border-subtle">
            <span className="text-[11px] uppercase tracking-wider font-mono text-text-secondary">设置</span>
            <button onClick={onClose} className="text-text-secondary hover:text-text-primary text-sm">✕</button>
          </header>
          <div className="flex-1 overflow-y-auto no-scrollbar p-3 flex flex-col gap-3">
            {draft.map((src) => (
              <SourceRow key={src.id} src={src} onChange={(p) => updateLocal(src.id, p)} />
            ))}
          </div>
          <footer className="px-3 py-2 border-t border-subtle flex justify-end gap-2">
            <button
              onClick={onClose}
              className="px-3 py-1 text-[11px] rounded-full border border-subtle text-text-secondary hover:bg-bg-surface-hover"
            >取消</button>
            <button
              onClick={save}
              className="px-3 py-1 text-[11px] rounded-full bg-accent-cyan/20 border border-accent-cyan/50 text-accent-cyan hover:bg-accent-cyan/30"
            >保存</button>
          </footer>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

function SourceRow({ src, onChange }: { src: SourceConfig; onChange: (p: Partial<SourceConfig>) => void }) {
  return (
    <div className="bg-bg-surface border border-subtle rounded-xl p-3 flex flex-col gap-2">
      <div className="flex items-center justify-between">
        <span className="text-[12px] text-text-primary font-medium">{src.name}</span>
        <Toggle checked={src.enabled} onChange={(v) => onChange({ enabled: v })} />
      </div>
      <select
        value={src.refresh_interval_sec}
        onChange={(e) => onChange({ refresh_interval_sec: Number(e.target.value) })}
        disabled={!src.enabled}
        className="bg-bg-primary border border-subtle rounded-md px-2 py-1 text-[11px] font-mono text-text-secondary disabled:opacity-50"
      >
        {FREQ_OPTIONS.map((o) => (
          <option key={o.value} value={o.value}>{o.label}</option>
        ))}
      </select>
      {src.last_error && (
        <span className="text-[10px] text-source-arxiv">⚠ {src.last_error}</span>
      )}
    </div>
  );
}

function Toggle({ checked, onChange }: { checked: boolean; onChange: (v: boolean) => void }) {
  return (
    <button
      onClick={() => onChange(!checked)}
      className={`w-9 h-5 rounded-full transition-colors ${checked ? 'bg-accent-cyan/60' : 'bg-bg-surface-hover'}`}
    >
      <span className={`block w-4 h-4 rounded-full bg-white shadow transform transition-transform ${checked ? 'translate-x-4' : 'translate-x-0.5'}`} />
    </button>
  );
}
```

- [ ] **Step 2: 把 SettingsPanel 接到 App**

修改 `src/App.tsx` 加 import + 渲染：

```tsx
import { SettingsPanel } from './components/SettingsPanel';
// ...
return (
  <div className="relative h-full ...">
    <TitleBar onSettings={() => setShowSettings(true)} />
    {/* ... */}
    <SettingsPanel open={showSettings} onClose={() => setShowSettings(false)} />
  </div>
);
```

注意：根容器加 `relative` 让 `SettingsPanel` 的 `absolute` 生效。

- [ ] **Step 3: 验收**

启动 dev，点齿轮 → 设置面板从透明叠加上来。能切换开关、改频率、保存。保存后状态栏的源数量随之变。

- [ ] **Step 4: Commit**

```bash
git add .
git commit -m "feat(ui): SettingsPanel with source toggle + frequency dropdown"
```

---

### Task 4.4: 应用级设置（窗口位置 + 自启动）

**Files:**
- Modify: `src-tauri/src/commands.rs` — 加 get_app_settings / update_app_settings
- Modify: `src-tauri/src/db/queries.rs` — settings 表读写
- Modify: `src/components/SettingsPanel.tsx` — 加 app settings 区域

- [ ] **Step 1: 在 Rust 加 settings 读写 + 命令**

`src-tauri/src/db/queries.rs` 末尾追加：

```rust
pub fn get_setting(conn: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row("SELECT value FROM settings WHERE key = ?1", params![key], |r| r.get(0))
        .map(Some)
        .or_else(|e| if matches!(e, rusqlite::Error::QueryReturnedNoRows) { Ok(None) } else { Err(e) })
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}
```

`src-tauri/src/commands.rs` 末尾追加：

```rust
#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct AppSettings {
    pub window_corner: String,  // "top-left" | "top-right" | "bottom-left" | "bottom-right"
    pub autostart: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self { window_corner: "top-right".into(), autostart: false }
    }
}

#[tauri::command]
pub fn get_app_settings(db: State<Db>) -> Result<AppSettings, String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    let json = queries::get_setting(&conn, "app").map_err(|e| e.to_string())?;
    Ok(json.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
}

#[tauri::command]
pub fn update_app_settings(
    app: AppHandle,
    db: State<Db>,
    settings: AppSettings,
) -> Result<(), String> {
    {
        let conn = db.0.lock().map_err(|e| e.to_string())?;
        let s = serde_json::to_string(&settings).map_err(|e| e.to_string())?;
        queries::set_setting(&conn, "app", &s).map_err(|e| e.to_string())?;
    }

    // 立即应用：窗口位置
    if let Some(window) = app.get_webview_window("main") {
        #[cfg(target_os = "macos")]
        unsafe {
            if let Some((sw, sh)) = crate::macos_window::main_screen_size() {
                let size = window.outer_size().ok();
                let (w, h) = size.map(|s| (s.width as f64, s.height as f64)).unwrap_or((320.0, 288.0));
                let pad = 16.0;
                let (x, y) = match settings.window_corner.as_str() {
                    "top-left"     => (pad, pad),
                    "top-right"    => (sw - w - pad, pad),
                    "bottom-left"  => (pad, sh - h - pad),
                    "bottom-right" => (sw - w - pad, sh - h - pad),
                    _ => (sw - w - pad, pad),
                };
                let _ = window.set_position(tauri::LogicalPosition::new(x, y));
            }
        }
    }

    // 自启动
    use tauri_plugin_autostart::ManagerExt;
    let autostart_manager = app.autolaunch();
    if settings.autostart {
        let _ = autostart_manager.enable();
    } else {
        let _ = autostart_manager.disable();
    }

    Ok(())
}
```

注册到 `lib.rs` 的 `invoke_handler`：

```rust
.invoke_handler(tauri::generate_handler![
    commands::get_news,
    commands::get_sources,
    commands::update_source,
    commands::refresh_all,
    commands::open_url,
    commands::get_app_settings,
    commands::update_app_settings,
])
```

并在 plugin 链上加 autostart：

```rust
.plugin(tauri_plugin_autostart::init(
    tauri_plugin_autostart::MacosLauncher::LaunchAgent,
    None,
))
```

- [ ] **Step 2: 前端 store + IPC 加 app settings**

`src/types.ts` 加：
```typescript
export interface AppSettings {
  window_corner: 'top-left' | 'top-right' | 'bottom-left' | 'bottom-right';
  autostart: boolean;
}
```

`src/lib/tauri.ts` 加：
```typescript
import type { AppSettings } from '../types';
// ... 在 api 对象中加：
getAppSettings: () => invoke<AppSettings>('get_app_settings'),
updateAppSettings: (settings: AppSettings) => invoke<void>('update_app_settings', { settings }),
```

`src/store.ts` 在 State 中加 `appSettings: AppSettings | null`，加 actions `loadAppSettings` / `updateAppSettings`，方式同 sources。

- [ ] **Step 3: 在 SettingsPanel 加应用区域**

在 `SettingsPanel` 的 sources 列表上方加：

```tsx
{appSettings && (
  <div className="bg-bg-surface border border-subtle rounded-xl p-3 flex flex-col gap-2">
    <span className="text-[11px] uppercase tracking-wider font-mono text-text-secondary">应用</span>
    <label className="flex items-center justify-between text-[12px]">
      <span>窗口位置</span>
      <select
        value={appSettings.window_corner}
        onChange={(e) => setAppDraft({ ...appDraft, window_corner: e.target.value as any })}
        className="bg-bg-primary border border-subtle rounded-md px-2 py-1 text-[11px] font-mono"
      >
        <option value="top-left">左上</option>
        <option value="top-right">右上</option>
        <option value="bottom-left">左下</option>
        <option value="bottom-right">右下</option>
      </select>
    </label>
    <label className="flex items-center justify-between text-[12px]">
      <span>开机自启</span>
      <Toggle checked={appDraft.autostart} onChange={(v) => setAppDraft({ ...appDraft, autostart: v })} />
    </label>
  </div>
)}
```

`save` 函数里加 `await api.updateAppSettings(appDraft)`。

- [ ] **Step 4: Commit + tag M4**

```bash
git add .
git commit -m "feat(settings): window corner + autostart with immediate apply

M4 Task 4.4: AppSettings persisted to settings table.
- Backend: get_app_settings / update_app_settings, autostart plugin wired
- Frontend: SettingsPanel shows app section with corner dropdown + autostart toggle
- Saving immediately moves window + (de)registers launch agent"
git tag m4-complete
```

---

## M4 完成验收

- [ ] 刷新时卡片 stagger 入场动画流畅，无卡顿
- [ ] 状态栏显示源数量、错误数、最后更新时间
- [ ] 设置面板能改源开关和频率，保存后立即生效（状态栏数字变）
- [ ] 设置面板能改窗口位置（左上/右上/左下/右下），保存后窗口立即移动
- [ ] 开机自启开关能切换（验证：打开后重启系统看是否自启动）
- [ ] git tag `m4-complete`

**通过后** 进入 M5：错误处理 + 日志 + 容错。

---

# M5 · 错误处理 + 日志 + 容错

**目标**：日志写到 `~/Library/Logs/news-widget/app.log`，按天滚动保留 7 天。设置面板和状态栏对错误源有可见提示。一个 provider 抛 panic 不会让整个 scheduler 崩溃。

**预计耗时**：2-3 小时

---

### Task 5.1: tracing 日志配置

**Files:**
- Create: `src-tauri/src/logging.rs`
- Modify: `src-tauri/src/lib.rs` — 在 setup 起始处调用 logging::init()

- [ ] **Step 1: 写 `src-tauri/src/logging.rs`**

```rust
//! Tracing setup: stdout + rolling file in ~/Library/Logs/news-widget/.

use std::path::PathBuf;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

/// Returns the log directory path. Caller should ensure it exists.
pub fn log_dir() -> PathBuf {
    if let Some(home) = dirs::home_dir() {
        home.join("Library").join("Logs").join("news-widget")
    } else {
        std::env::temp_dir().join("news-widget-logs")
    }
}

/// Initialize logging. Must be called once, early in setup hook.
/// Returns a guard that must be kept alive (otherwise file appender flushes on drop).
pub fn init() -> tracing_appender::non_blocking::WorkerGuard {
    let dir = log_dir();
    std::fs::create_dir_all(&dir).ok();

    let file_appender = tracing_appender::rolling::daily(&dir, "app.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,news_widget_app_lib=debug"));

    tracing_subscriber::registry()
        .with(env_filter)
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(std::io::stdout)
                .with_target(false)
                .compact(),
        )
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(non_blocking)
                .with_target(false)
                .with_ansi(false),
        )
        .init();

    tracing::info!("logging initialized; log dir: {:?}", dir);
    guard
}
```

加依赖：

```toml
[dependencies]
dirs = "5"
```

- [ ] **Step 2: 在 lib.rs setup 顶部初始化 + 保留 guard**

```rust
pub mod logging;
// ...

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _log_guard = logging::init();  // 必须保留到进程结束

    tauri::Builder::default()
        // ... 其他 plugins
        .setup(|app| {
            // ...
            Ok(())
        })
        // ...
        .run(tauri::generate_context!())
        .expect("error while running tauri application");

    // _log_guard 在这里 drop，flush 日志
}
```

- [ ] **Step 3: 加 `open_log_dir` 命令**

`src-tauri/src/commands.rs` 末尾：

```rust
#[tauri::command]
pub fn open_log_dir(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dir = crate::logging::log_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}
```

注册到 invoke_handler。前端 `lib/tauri.ts` 加 `openLogDir: () => invoke<void>('open_log_dir')`。

- [ ] **Step 4: 在 SettingsPanel 加"打开日志目录"按钮**

`SettingsPanel.tsx` 的应用设置区域加：

```tsx
<button
  onClick={() => api.openLogDir()}
  className="self-start px-3 py-1 text-[11px] rounded-full border border-subtle text-text-secondary hover:bg-bg-surface-hover"
>
  打开日志目录
</button>
```

- [ ] **Step 5: 跑 dev + 验证日志文件**

```bash
pnpm tauri dev &
sleep 5
ls ~/Library/Logs/news-widget/
tail -20 ~/Library/Logs/news-widget/app.log.$(date +%Y-%m-%d)
```

**Expected:** 日志文件存在，包含 `logging initialized` / `db initialized` 等信息。

- [ ] **Step 6: Commit**

```bash
git add .
git commit -m "feat(logging): tracing → ~/Library/Logs/news-widget/ daily rotation

M5 Task 5.1:
- logging::init() returns WorkerGuard (kept alive in run())
- daily rotation, plain ANSI to stdout, no-ansi to file
- Settings panel has 'open log dir' button
- open_log_dir command exposed via tauri-plugin-opener"
```

---

### Task 5.2: Provider panic 隔离 + 容错测试

**Files:**
- Modify: `src-tauri/src/scheduler.rs` — 用 `tokio::task::spawn` 隔离 panic
- Create: `src-tauri/tests/scheduler_resilience_test.rs`

- [ ] **Step 1: 改 scheduler 用 spawn 包装 fetch**

修改 `src-tauri/src/scheduler.rs` 的 `schedule_one`：

```rust
pub async fn schedule_one(
    app: AppHandle,
    provider: Arc<dyn SourceProvider>,
    config: serde_json::Value,
    refresh_interval_sec: u64,
) {
    let mut backoff = BackoffState::default();
    loop {
        let id = provider.id();

        // 用 spawn + JoinHandle 隔离 panic
        let provider_clone = provider.clone();
        let config_clone = config.clone();
        let join_result = tokio::spawn(async move {
            provider_clone.fetch(&config_clone).await
        }).await;

        let result = match join_result {
            Ok(r) => r,
            Err(e) if e.is_panic() => {
                tracing::error!("source {} PANICKED: {:?}", id, e);
                Err(crate::providers::ProviderError::Parse(format!("panic: {:?}", e)))
            }
            Err(e) => Err(crate::providers::ProviderError::Parse(e.to_string())),
        };

        match result {
            Ok(items) => {
                // ... 原有处理
            }
            Err(e) => {
                // ... 原有处理
            }
        }
    }
}
```

- [ ] **Step 2: 写测试 `src-tauri/tests/scheduler_resilience_test.rs`**

```rust
//! Verify scheduler keeps running after a provider panics.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use news_widget_app_lib::providers::{NewsItem, ProviderError, SourceProvider};

struct PanickingProvider {
    calls: Arc<AtomicUsize>,
}

#[async_trait]
impl SourceProvider for PanickingProvider {
    fn id(&self) -> &'static str { "panicker" }
    fn display_name(&self) -> &'static str { "Panicker" }
    async fn fetch(&self, _: &serde_json::Value) -> Result<Vec<NewsItem>, ProviderError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        panic!("intentional panic for test");
    }
}

#[tokio::test]
async fn panic_in_provider_is_caught() {
    let calls = Arc::new(AtomicUsize::new(0));
    let provider: Arc<dyn SourceProvider> = Arc::new(PanickingProvider { calls: calls.clone() });

    let provider_clone = provider.clone();
    let result = tokio::spawn(async move {
        provider_clone.fetch(&serde_json::Value::Null).await
    }).await;

    assert!(result.is_err(), "spawn should return Err for panic");
    assert!(result.as_ref().err().unwrap().is_panic());
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}
```

注：`schedule_one` 本身因为是无限循环，难以直接测；这里测的是 `tokio::spawn` 对 panic 的隔离行为，配合代码 review 验证调度循环不会崩。

- [ ] **Step 3: 测试 + Commit**

```bash
cargo test --test scheduler_resilience_test
git add .
git commit -m "feat(scheduler): isolate provider panics via tokio::spawn

M5 Task 5.2: One bad provider can no longer take down the whole scheduler.
- schedule_one wraps fetch in spawn, catches JoinHandle::Err panic
- Test verifies spawn + panic detection contract"
```

---

### Task 5.3: DB 写入失败容错

**Files:**
- Modify: `src-tauri/src/scheduler.rs` — DB 错误降级处理
- Modify: `src-tauri/src/commands.rs` — 同样

- [ ] **Step 1: 把 unwrap 全部改为 if-let / map_err + warn**

搜索 `src-tauri/src/scheduler.rs` 和 `commands.rs` 中所有 `.unwrap()` 在 DB 操作上的，改为：

```rust
let conn_result = db.0.lock();
let conn = match conn_result {
    Ok(c) => c,
    Err(e) => {
        tracing::error!("db mutex poisoned: {}", e);
        // 退避 + continue
        tokio::time::sleep(Duration::from_secs(60)).await;
        continue;
    }
};
```

对于 `queries::insert_items` / `update_source_status` 失败，也用 `if let Err(e) = ... { tracing::warn!(...) }` 而不是 unwrap。

- [ ] **Step 2: 跑 cargo clippy 确保无 unwrap on DB**

```bash
cargo clippy -- -D clippy::unwrap_used  # 临时开 deny
```

如果有遗漏，按 lint 提示改。改完撤回 lint 设置。

- [ ] **Step 3: Commit**

```bash
git add .
git commit -m "refactor(resilience): replace unwrap on DB ops with logged warn + continue

M5 Task 5.3: Scheduler / commands no longer crash on transient DB errors."
```

---

### Task 5.4: M5 完成验收

- [ ] **Step 1: 模拟一个源失败，确认其他源继续工作**

临时把 `src-tauri/src/providers/aibase.rs` 的 `URL` 改成一个不存在的域名（如 `https://nonexistent-domain-test.invalid`）。

```bash
pnpm tauri dev
```

观察：
- 控制台应该看到 `source aibase fetch failed: ...` 日志
- 状态栏应该有 1 个红点
- 其他 4 个源仍正常工作，新闻列表有数据
- 设置面板里 aibase 的卡片显示 ⚠ 错误信息

测试完恢复正确 URL。

- [ ] **Step 2: tag M5**

```bash
git tag m5-complete
```

---

## M5 完成验收

- [ ] 日志文件按天写入 `~/Library/Logs/news-widget/app.log.YYYY-MM-DD`
- [ ] 设置面板"打开日志目录"按钮工作
- [ ] 一个源 panic 不影响 scheduler 主循环
- [ ] 一个源 fetch 失败/网络错误不影响其他源
- [ ] DB 暂时锁定不会让程序崩溃，会退避重试
- [ ] git tag `m5-complete`

**通过后** 进入 M6：打包 + CI + README。

---

# M6 · 打包 + CI + README

**目标**：能产出 `.dmg` 文件让另一台 Mac 装上跑；GitHub Actions 跑 PR 校验 + tag 触发 Release；README 让新用户能装起来。

**预计耗时**：3-4 小时

---

### Task 6.1: 应用图标

**Files:**
- Create: `src-tauri/icons/` 整套图标
- Modify: `src-tauri/tauri.conf.json` — 引用图标

- [ ] **Step 1: 准备一张 1024×1024 PNG**

用任何工具（Figma / 在线生成器 / Midjourney）做一张方形 1024×1024 PNG，主题 "AI 新闻 / 深空脉冲"。放到 `src-tauri/icon.png`。

可选：用一个 Unicode 字符做占位（比如 ⚡），后续替换。

```bash
# 简单占位：用 ImageMagick 生成（可选）
magick -size 1024x1024 xc:'#0c0e14' \
  -fill '#7dd3fc' -gravity center \
  -font Arial-Bold -pointsize 600 -annotate +0+50 '⚡' \
  src-tauri/icon.png
```

- [ ] **Step 2: 用 Tauri CLI 生成全套**

```bash
pnpm tauri icon src-tauri/icon.png
```

**Expected:** `src-tauri/icons/` 下出现一堆 `32x32.png` / `128x128.png` / `icon.icns` / `icon.ico` 等。

- [ ] **Step 3: 检查 `tauri.conf.json` 引用**

确认 `bundle.icon` 字段：

```json
"bundle": {
  "icon": [
    "icons/32x32.png",
    "icons/128x128.png",
    "icons/128x128@2x.png",
    "icons/icon.icns",
    "icons/icon.ico"
  ]
}
```

- [ ] **Step 4: Commit**

```bash
git add src-tauri/icon.png src-tauri/icons/
git commit -m "feat(brand): app icon + macOS .icns variants

M6 Task 6.1: Generated via 'pnpm tauri icon'."
```

---

### Task 6.2: 打包 .dmg + 本地验证

**Files:**
- Modify: `src-tauri/tauri.conf.json` — bundle 配置

- [ ] **Step 1: 配置 `bundle` 字段**

`src-tauri/tauri.conf.json` 的 `bundle` 对象：

```json
"bundle": {
  "active": true,
  "targets": ["dmg", "app"],
  "category": "Productivity",
  "shortDescription": "AI news desktop widget",
  "longDescription": "A floating macOS desktop widget that aggregates AI news from HackerNews, arXiv, 36Kr, AIbase Daily, and ai-bot.cn.",
  "icon": [
    "icons/32x32.png",
    "icons/128x128.png",
    "icons/128x128@2x.png",
    "icons/icon.icns"
  ],
  "macOS": {
    "minimumSystemVersion": "11.0",
    "exceptionDomain": ""
  }
}
```

`productName` 字段：

```json
"productName": "News Widget"
```

- [ ] **Step 2: 跑 release build**

```bash
pnpm tauri build
```

这会跑 ~5-10 分钟。**Expected:** `src-tauri/target/release/bundle/dmg/News Widget_0.1.0_aarch64.dmg`（或 universal）。

- [ ] **Step 3: 在另一个用户/clean 环境测试 .dmg**

```bash
open "src-tauri/target/release/bundle/dmg/News Widget_0.1.0_aarch64.dmg"
```

把 News Widget.app 拖到 Applications。从 Launchpad 启动。

**首次启动会被 Gatekeeper 拦截** — 在 Finder Applications 文件夹右键 News Widget → "打开" → "仍要打开"。

**预期**：窗口出现，DB 在 `~/Library/Application Support/com.zhangapple.news-widget/news.sqlite` 自动创建，正常拉数据。

- [ ] **Step 4: Commit**

```bash
git add .
git commit -m "feat(bundle): configure .dmg packaging for macOS distribution

M6 Task 6.2: First .dmg produced. Tested on local clean install."
```

---

### Task 6.3: GitHub Actions CI + Release

**Files:**
- Create: `.github/workflows/ci.yml`
- Create: `.github/workflows/release.yml`

- [ ] **Step 1: 写 `.github/workflows/ci.yml`**

```yaml
name: CI

on:
  pull_request:
  push:
    branches: [main]

jobs:
  rust:
    name: Rust (fmt + clippy + test)
    runs-on: macos-latest
    defaults:
      run:
        working-directory: src-tauri
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy
      - uses: Swatinem/rust-cache@v2
        with:
          workspaces: src-tauri
      - run: cargo fmt --check
      - run: cargo clippy -- -D warnings
      - run: cargo test --release

  frontend:
    name: Frontend (lint + test + build)
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: pnpm/action-setup@v3
        with:
          version: 9
      - uses: actions/setup-node@v4
        with:
          node-version: 20
          cache: pnpm
      - run: pnpm install --frozen-lockfile
      - run: pnpm tsc --noEmit
      - run: pnpm vite build
```

- [ ] **Step 2: 写 `.github/workflows/release.yml`**

```yaml
name: Release

on:
  push:
    tags: ['v*']

jobs:
  build-and-release:
    runs-on: macos-latest
    permissions:
      contents: write
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - uses: pnpm/action-setup@v3
        with:
          version: 9
      - uses: actions/setup-node@v4
        with:
          node-version: 20
          cache: pnpm
      - uses: Swatinem/rust-cache@v2
        with:
          workspaces: src-tauri

      - name: Install dependencies
        run: pnpm install --frozen-lockfile

      - name: Build Tauri app
        run: pnpm tauri build

      - name: Upload .dmg to GitHub Release
        uses: softprops/action-gh-release@v2
        with:
          files: |
            src-tauri/target/release/bundle/dmg/*.dmg
          generate_release_notes: true
```

- [ ] **Step 3: 推到 GitHub（需要先创建仓库）**

如果你还没在 GitHub 上建仓库：

```bash
# 在 GitHub web 上创建 news-widget 仓库（private 或 public 都行）
git remote add origin git@github.com:<your-username>/news-widget.git
git branch -M main
git push -u origin main --tags
```

CI 会立即对 main push 触发一次。

- [ ] **Step 4: 测试 release flow**

```bash
git tag v0.1.0
git push origin v0.1.0
```

去 GitHub Actions 看 `release` workflow 跑完，应该有一个 v0.1.0 release 带 .dmg attachment。

- [ ] **Step 5: Commit**

```bash
git add .
git commit -m "ci: GitHub Actions for PR + tag release

M6 Task 6.3:
- ci.yml: runs fmt/clippy/test on Rust + tsc + vite build on frontend
- release.yml: builds .dmg on macos-latest, attaches to GitHub Release
- v0.1.0 tag verifies end-to-end"
```

---

### Task 6.4: README

**Files:**
- Create: `README.md`

- [ ] **Step 1: 写 README**

```markdown
# News Widget

AI 新闻桌面部件 — 一个常驻 macOS 桌面右上角的小窗，聚合 5 个 AI 新闻源，每小时自动刷新。

![status](https://img.shields.io/badge/platform-macOS-lightgrey)
![status](https://img.shields.io/badge/status-MVP-orange)

## 功能

- 🪟 macOS 桌面部件层（在所有窗口之后、壁纸之上）
- 📰 5 个聚合源：HackerNews · arXiv cs.AI · 36氪 AI · AIbase Daily · ai-bot.cn
- 🔄 每小时自动刷新（可在设置中改）
- 🔗 点击标题用系统浏览器打开原文
- ⚙️ 设置面板：源开关 / 频率 / 窗口位置 / 开机自启
- 🌌 视觉：immersive 深空风格（毛玻璃 + 冷青光 accent）

## 安装（用户）

1. 从 [Releases](../../releases) 下载最新 `.dmg`
2. 双击挂载，把 `News Widget.app` 拖到 `Applications`
3. **首次启动**：Finder 中右键 → "打开" → "仍要打开"（绕过 Gatekeeper，因为应用未做 Apple 公证签名）
4. 窗口默认出现在屏幕右上角；用 macOS "显示桌面"手势可以看到它

> 应用只在你本机运行，不上传任何数据。所有抓取通过 HTTPS 直接访问公开数据源。

## 数据存放

- 数据库：`~/Library/Application Support/com.zhangapple.news-widget/news.sqlite`
- 日志：`~/Library/Logs/news-widget/app.log.<date>`

卸载：删除 `Applications/News Widget.app` + 上述两个目录。

## 开发（开发者）

需要：macOS · Xcode CLT · Rust 1.75+ · Node 20+ · pnpm 9+

```bash
git clone <this-repo>
cd news-widget
pnpm install
pnpm tauri dev
```

构建 `.dmg`：

```bash
pnpm tauri build
# 产物：src-tauri/target/release/bundle/dmg/*.dmg
```

跑测试：

```bash
cd src-tauri && cargo test
pnpm tsc --noEmit
```

## 架构

```
Tauri (Rust + React)
├─ Rust core
│  ├─ providers/      5 个 SourceProvider 实现
│  ├─ scheduler.rs    每源独立 tokio task + 指数退避
│  ├─ db/             SQLite (rusqlite)
│  ├─ commands.rs     IPC handlers
│  └─ macos_window.rs NSWindow 桌面部件层桥接
└─ React frontend
   ├─ App.tsx
   ├─ store.ts        Zustand
   └─ components/     NewsCard / NewsList / SettingsPanel / ...
```

详细设计：[docs/superpowers/specs/2026-05-04-news-widget-s1-design.md](docs/superpowers/specs/2026-05-04-news-widget-s1-design.md)

实施计划：[docs/superpowers/plans/2026-05-04-news-widget-s1-implementation.md](docs/superpowers/plans/2026-05-04-news-widget-s1-implementation.md)

## 数据源

| 源 | 接口 | 频率默认 |
|---|---|---|
| HackerNews | Firebase API + AI 关键词过滤 | 1h |
| arXiv cs.AI | Atom XML | 24h |
| 36氪 AI | HTML (Next.js __NEXT_DATA__ + DOM fallback) | 1h |
| AIbase Daily | HTML | 2h |
| ai-bot.cn | RSS（首选）/ HTML（fallback） | 1h |

## 路线图

- ✅ S1 (当前): MVP 桌面部件
- 🚧 S2: 选条目 → LLM 生成文章 + 配图（素材池）
- 🔮 S3: 一键填充到「人人都是产品经理」/ 小红书发布草稿（**不做全自动发布**，合规原因）

## 已知限制

- 仅 macOS，没做 Windows/Linux 支持
- 应用未签名公证，首次启动需要绕过 Gatekeeper
- 部分国内源可能因网站改版而暂时失效（fixture-driven 测试可快速修复）
- 不抓需要登录的源（Twitter/小红书/抖音不在 S1 范围）

## License

MIT (or your choice).
```

- [ ] **Step 2: Commit + 完成 M6**

```bash
git add README.md
git commit -m "docs: README with install + dev + architecture sections

M6 Task 6.4: User-facing entrypoint."
git tag m6-complete
git tag s1-mvp-complete
```

---

## M6 完成验收

- [ ] `.dmg` 在另一台 Mac 上能装上、能跑（包括 Gatekeeper 绕过流程已经验证）
- [ ] CI workflow 在 PR 上跑通
- [ ] Release workflow 在 v0.1.0 tag 上产出 .dmg attachment
- [ ] README 让 0 上下文新用户能装起来
- [ ] git tag `m6-complete` 和 `s1-mvp-complete`

---

# 全部完成！🎉

## 整体验收 (S1 MVP 全部 done)

按 spec 第 20 节验收清单：

- [ ] macOS `.dmg` 能装在另一台 Mac 上直接跑
- [ ] 窗口出现在桌面部件层
- [ ] 5 个源都能至少拉到一次数据
- [ ] 单源失败不影响其他源
- [ ] 手动刷新按钮工作，卡片 stagger 动画流畅
- [ ] 点击条目打开系统浏览器
- [ ] 设置面板能改源开关和频率，改动立即生效
- [ ] 重启应用后，之前拉的数据还在
- [ ] 状态栏显示"最后更新 N 分钟前"且每分钟递增
- [ ] `cargo test` 和 `pnpm test` 全绿
- [ ] README 能指导一个新用户装起来

## 后续

接下来要继续做：

1. **S2 设计阶段**：用 brainstorming skill 重启一轮，专门设计"选新闻 → LLM 生成文章 + 配图"
2. **S3 设计阶段**：在 S2 完成后，专门设计"半自动发布到外部平台"
3. **S1 优化**：根据日用反馈，迭代 V1.x（如全文搜索、收藏、全键盘操作）

---

# 自检（writing-plans skill）

## Spec 覆盖

| Spec 章节 | 覆盖 task |
|---|---|
| §1-3 背景/目标/非目标 | Plan 头部 + M0-M6 整体范围声明 |
| §4 高层架构 | M1 (壳) + M2 (provider/scheduler) 拼出 |
| §5 数据模型 | M1 Task 1.4 + M2 Task 2.7 |
| §6 SourceProvider trait | M2 Tasks 2.1-2.6 |
| §7 IPC 接口 | M3 Task 3.1 + M4 Task 4.4 |
| §8 NSWindow 桥接 | M1 Task 1.3 |
| §9 前端组件 | M3 Tasks 3.2-3.6 + M4 Tasks 4.1-4.4 |
| §10 视觉规范 | M1 Task 1.2 (Tailwind) + M3 (component CSS) + M4 Task 4.1 (motion) |
| §10.5 依赖清单 | M1 Task 1.2 |
| §11 错误处理 | M5 Tasks 5.2-5.3 |
| §12 日志 | M5 Task 5.1 |
| §13 测试策略 | TDD 贯穿 M1.4, M2.2-2.8, M5.2 |
| §14 打包 | M6 Tasks 6.1-6.2 |
| §15 CI | M6 Task 6.3 |
| §16 项目结构 | 文件结构总览 + 各 task |
| §17 里程碑 | M0-M6 一一对应 |
| §18 风险 | M0 Task 0.5 (decision) + M5 Tasks (容错) |
| §19 V2 预留 | 在 plan 头部 + Roadmap 注明 |
| §20 验收清单 | M6 末尾整体验收清单 |

## 占位符扫描

- 文中提到 "实施时根据 M0 实际改顺序"、"如果 spike 选了 RSS / 选了 HTML" — 这些是**有意的条件分支**（取决于 M0 结果），不是 placeholder。Task 0.5 强制把这些决策固化下来。
- `<RSS_URL_FROM_SPIKE>` (M2 Task 2.6 Step 1) 是占位符，但前面有"根据 spike 决策"的明确说明，可以接受。

## 类型一致性

- `NewsItem` (Rust struct) 和 `NewsItem` (TS interface) 字段一一对应 ✅
- `SourceConfig` 同上 ✅
- IPC commands 入参 (Rust `#[tauri::command]` 函数签名) 与前端 `invoke()` 调用一致 ✅
- Event payload 类型在 Rust `app.emit()` 和 TS `listen<T>` 上对齐 ✅

## 范围

- 单一 plan，单一可交付物（S1 MVP）✅
- 没有把 S2/S3 内容混进来 ✅

