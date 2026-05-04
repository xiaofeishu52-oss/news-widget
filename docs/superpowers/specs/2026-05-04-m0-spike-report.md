# M0 Spike Report — News Source Reachability

**Date:** 2026-05-04
**Outcome:** ✅ **PASS** — all 5 sources reachable, fixtures generated, no source needs replacement.

## Summary

| Source     | Status   | Strategy                                | Items / run | Notes                                                |
|------------|----------|-----------------------------------------|------------:|------------------------------------------------------|
| HackerNews | ✅ PASS  | Firebase API + AI keyword regex         |           7 | Stable; scanned 100 top stories, 7 matched           |
| arXiv      | ✅ PASS  | Atom XML at export.arxiv.org            |          20 | Stable; cs.AI category, sortBy=submittedDate         |
| 36氪       | ✅ PASS  | DOM fallback (NEXT_DATA shape mismatched) |          20 | `div.information-flow-item` selector reliable       |
| AIbase     | ✅ PASS  | HTML — `a[href*='/daily/']` selector    |          20 | English-localized "AI Daily" digest, 1 article/day   |
| ai-bot.cn  | ✅ PASS  | HTML — `div.news-content h2` (RSS dead) |          50 | UTF-8 forced; 584 h2 nodes, capped to 50 latest      |

Total verified items in fixtures: **117**.

---

## Per-Source Findings

### HackerNews

- **Endpoints:**
  - `GET https://hacker-news.firebaseio.com/v0/topstories.json` → array of ≤500 IDs
  - `GET https://hacker-news.firebaseio.com/v0/item/{id}.json` → story object
- **AI keyword regex:**
  ```
  \b(AI|LLM|GPT|Claude|Gemini|OpenAI|Anthropic|DeepSeek|Llama|Mistral|
     transformer|neural network|machine learning|artificial intelligence)\b
  ```
  Case-insensitive. Matches title only (we don't fetch body for filtering).
- **Pagination / volume:** scan top 100, take first 10 matches.
- **Rate limits:** none observed; spike polls with 0.2s sleep every 10 items as politeness.
- **Failure modes:** none seen. If a hot day has < 3 AI matches in top 100, fall back to top 200 or relax keywords.

### arXiv

- **Endpoint:**
  ```
  GET http://export.arxiv.org/api/query
      ?search_query=cat:cs.AI
      &sortBy=submittedDate
      &sortOrder=descending
      &max_results=20
  ```
- **Parser:** Atom XML. Per `<entry>`, extract:
  - `<id>` → `external_id` = last URL segment (e.g. `2605.00814v1`)
  - `<title>` → trim + collapse whitespace
  - `<summary>` → trim + collapse + truncate to 500 chars
  - `<published>` → ISO-8601 string
  - `<link title="pdf">` → href (preferred over `<id>` URL for direct PDF)
- **Rate limits:** arXiv asks for ≥3s between requests. MVP polls once per 24h, well within budget.
- **Failure modes:** occasional limiter on export.arxiv.org returning 503. Retry once with 30s delay.

### 36氪 (kr36)

- **URL:** `https://36kr.com/information/AI`
- **Strategy chosen:** **DOM fallback** (the `__NEXT_DATA__` JSON did not contain an article list matching our heuristic — the rendered list seems to be hydrated from a different shape than the spike's walker handles. Rather than dig deeper, we use the SSR'd DOM which is reliable.)
- **Selector:** `div.information-flow-item` (winner among `div.information-flow-item` / `div.article-item` / `a[href^='/p/']`)
- **Field extraction (per card):**
  - `<a href="/p/{id}">` → `url` (prepend `https://36kr.com`); `external_id` = trailing path segment
  - inner `a.article-item-title` / `h3` / `.title` → `title`
  - `published_at` not in card; left null (would require fetching the article page)
- **Headers:** desktop Chrome User-Agent + `Accept-Language: zh-CN,zh;q=0.9`. Without UA the response was empty in some past attempts (per spec; not observed during this spike).
- **Failure modes:** if 36氪 ships a layout change, the selector may break. Plan: M2 logs raw HTML on parse-fail and we update the selector.
- **For M2:** if we want `published_at`, do a second fetch per item to `https://36kr.com/p/{id}` and parse `<time>` from the article header. Out of scope for MVP — leave null.

### AIbase

- **URL:** `https://news.aibase.com/daily`
- **Strategy chosen:** **HTML** with `a[href*='/daily/']` selector.
- **Page shape:** site is now English-localized "AI Daily" digest. Each entry on the index is one daily roll-up article (e.g. `[27658] AI Daily: DeepSeek Image Recognition Mode Beta Test; Xiaohongshu Establishes AI ...`). One entry per day, contents are multi-headline summaries — for MVP we treat each daily as **one** news item; M2 won't attempt to split into sub-headlines (would require fetching the article body, out of scope).
- **Field extraction:**
  - `<a href="/daily/{numeric_id}">` text → `title`; `external_id` = numeric ID
  - `published_at` not present in index; left null
- **Failure modes:** robust during spike. If the site reverts/redesigns, the candidate-selector list (`article.post-card`, `div.article-item`, `li.list-item`, `a[href*='/daily/']`, `a[href*='/news/']`) tries each in order.

### ai-bot.cn

- **URL:** `https://ai-bot.cn/daily-ai-news/`
- **Strategy chosen:** **HTML** (RSS rejected).
- **RSS attempted endpoints (all dead):**
  - `https://ai-bot.cn/feed/`
  - `https://ai-bot.cn/daily-ai-news/feed/`
  - `https://ai-bot.cn/?feed=rss2`

  All three return a 239-char HTML stub instead of RSS XML. RSS appears disabled site-wide; spike report records this so M2 doesn't waste a fetch on each refresh trying the RSS path.
- **Page shape:** `/daily-ai-news/` is a **single long aggregated article**, not a list page. Each individual headline is an `<h2>` inside `<div class="news-content">`, with an embedded `<a>` linking to the source (mp.weixin.qq.com / ithome.com / ai-bot.cn / etc.). 584 h2 nodes on the page during this spike.
- **Selector:** `div.news-content h2`
- **Field extraction:**
  - `h2.text` → `title`
  - `h2 a[href]` → `url` (raw outbound to source publisher)
  - `external_id` = `sha1(title + "|" + url)[:16]` — items have no native ID and outbound URLs span many domains
  - `published_at` left null (the digest groups by day in section headers, not per-h2)
- **Encoding gotcha (FIXED):** ai-bot.cn responses lack a `Content-Type: charset=...` header; `requests` defaulted to ISO-8859-1, mangling Chinese titles. Forced `r.content.decode("utf-8")`. M2 must do the same in Rust (`reqwest::Response::bytes()` + `String::from_utf8_lossy`).
- **Item cap:** 50 latest. With 584 h2 nodes per page, hitting the cap is the normal case.

---

## Decisions

- ✅ **All 5 sources pass.** No replacements needed. Spec §6.4 stands.
- ✅ **No source needs cookies / anti-bot bypass / opencli.** Pure HTTP + HTML/JSON parsing is sufficient for S1.
- ⚠️ **`published_at` is null for 3 of 5 sources** (36氪, AIbase, ai-bot.cn). M2 will fall back to `fetched_at` for sort ordering and "X 分钟前" rendering when `published_at` is null. This is documented in spec §5 — already accounted for.
- ⚠️ **ai-bot.cn external_id is not stable across rewrites.** If the site re-titles the same headline, dedup will treat it as new. Acceptable for MVP (rare edge case); revisit if duplicate noise becomes a problem.

---

## M2 Implementation Cheat Sheet (固化要点)

Copy these directly into the corresponding Rust provider module.

### `providers/hackernews.rs`

```
TOP_URL  = "https://hacker-news.firebaseio.com/v0/topstories.json"
ITEM_URL = "https://hacker-news.firebaseio.com/v0/item/{id}.json"
SCAN_LIMIT = 100   // top stories to scan
TAKE_LIMIT = 10    // matches to keep
AI_REGEX = (?i)\b(AI|LLM|GPT|Claude|Gemini|OpenAI|Anthropic|DeepSeek|Llama|Mistral|transformer|neural network|machine learning|artificial intelligence)\b
DEFAULT_REFRESH_SEC = 3600
```

### `providers/arxiv.rs`

```
URL = "http://export.arxiv.org/api/query?search_query=cat:cs.AI&sortBy=submittedDate&sortOrder=descending&max_results=20"
PARSER = quick_xml (Atom)
NS_ATOM = "http://www.w3.org/2005/Atom"
DEFAULT_REFRESH_SEC = 86400  // once a day; arXiv asks for politeness
```

### `providers/kr36.rs`

```
URL = "https://36kr.com/information/AI"
HEADERS:
  User-Agent: Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36
  Accept-Language: zh-CN,zh;q=0.9,en;q=0.8
PARSER = scraper crate
PRIMARY_SELECTOR = "div.information-flow-item"
INNER_TITLE_SEL = "a.article-item-title, h3, .title"
INNER_LINK_SEL = "a[href^='/p/']"
URL_PREFIX = "https://36kr.com"
DEFAULT_REFRESH_SEC = 3600
NOTE: __NEXT_DATA__ heuristic skipped — DOM is the canonical path for this MVP.
```

### `providers/aibase.rs`

```
URL = "https://news.aibase.com/daily"
PARSER = scraper
PRIMARY_SELECTOR = "a[href*='/daily/']"
FALLBACK_SELECTORS = ["article.post-card", "div.article-item", "li.list-item", "a[href*='/news/']"]
TITLE_SEL = "h2, h3, .title, .post-title" (or anchor text if no inner heading)
DEFAULT_REFRESH_SEC = 7200   // every 2h; daily-cadence content
```

### `providers/aibotcn.rs`

```
URL = "https://ai-bot.cn/daily-ai-news/"
RSS = SKIP (all 3 candidates return 239-char HTML stub as of 2026-05-04)
PARSER = scraper
SELECTOR = "div.news-content h2"
INNER_LINK = "a[href]"
ENCODING = force UTF-8 (response headers omit charset, default decode is ISO-8859-1 in some HTTP libs)
EXTERNAL_ID = sha1(format!("{}|{}", title, url))[:16]
ITEM_CAP = 50
DEFAULT_REFRESH_SEC = 3600
```

---

## Fixtures inventory

All committed under `scripts/fixtures/`:

| File                 | Size      | Purpose                                       |
|----------------------|----------:|-----------------------------------------------|
| `hackernews.json`    | 1.7 KB    | 7 normalized items                            |
| `arxiv.json`         | 15 KB     | 20 normalized items                           |
| `arxiv_raw.xml`      | 51 KB     | Raw Atom for M2 quick-xml unit tests          |
| `kr36.json`          | 4.2 KB    | 20 normalized items                           |
| `kr36_raw.html`      | 121 KB    | Raw SSR HTML for M2 scraper unit tests        |
| `aibase.json`        | 17 KB     | 20 normalized items                           |
| `aibase_raw.html`    | 99 KB     | Raw HTML for M2 scraper unit tests            |
| `aibotcn.json`       | 11 KB     | 50 normalized items                           |
| `aibotcn_raw.html`   | 706 KB    | Raw HTML (large — single-page digest)         |

These fixtures are the **source of truth** for M2 provider unit tests. Any change to a source's parser must update both the spike script *and* the fixture.

---

## Verdict

**M0 closed.** Proceed to M1 (Tauri scaffold + NSWindow + SQLite seed).
