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

# M2-M6 待展开

> **占位**：M1 完成验收后，按相同颗粒度展开 M2-M6。
