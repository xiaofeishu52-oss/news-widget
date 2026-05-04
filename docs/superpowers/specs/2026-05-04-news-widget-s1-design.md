# AI 新闻桌面部件（S1 · MVP）· 设计文档

- **创建日期**：2026-05-04
- **子系统**：S1（3 个子系统中的第 1 个；S2 = 内容生成 agent，S3 = 多平台半自动发布，不在本文档范围内）
- **状态**：待实施
- **技术栈**：Tauri (Rust + React/TypeScript) + SQLite + framer-motion

---

## 1. 背景与动机

用户是一名产品经理 / 全栈工程师，希望在 macOS 桌面常驻一个 AI 新闻聚合窗口，作为日常工作时「背景浏览」信息入口。

**后续规划（不在本文档）**：
- S2：从 S1 的条目中选一条，用 LLM 生成文章 + 配图
- S3：把 S2 的产物一键送到「人人都是产品经理」和「小红书」的发布草稿（**不做全自动发布**，合规原因）

---

## 2. 目标（In-scope）

1. macOS 桌面部件层常驻窗口，屏幕右上/左上角可切换，尺寸按主屏宽度的 1/6 动态计算（`width = screen.width / 6`, `height = width * 0.9`；下限 280×280，上限 480×500），窗口启动时读取主屏尺寸并 resize
2. 聚合 5 个 AI 新闻源：HackerNews（AI 关键词过滤）、arXiv cs.AI、36氪 AI、AIbase Daily、ai-bot.cn
3. 每 1 小时自动拉取 + 顶部手动刷新按钮
4. 点击条目 → 系统浏览器打开原文
5. 设置面板：每源开关 / 每源刷新频率 / 窗口位置 / 开机自启
6. 本地持久化：SQLite 缓存已拉取条目（去重）
7. 视觉：`immersive` 深空风格（深黑蓝底 + 毛玻璃卡片 + 冷青光 accent）
8. 动画：moderate 级（卡片 stagger 入场 + 悬停微抬 + 刷新旋转 + 相对时间递增）
9. 可分发 `.dmg`，GitHub Actions 打包 CI，README 文档

---

## 3. 非目标（Out-of-scope）

- ❌ 任何社媒源（Twitter / 小红书 / 抖音 / 微博）——S1 不做，架构预留接口
- ❌ LLM 摘要 / 翻译 / 打标签——属 S2
- ❌ 文章生成 / 配图生成——属 S2
- ❌ 自动发布到外部平台——属 S3
- ❌ 全文搜索 / 收藏 / 已读未读——S1 不做，避免功能蔓延
- ❌ 内置 WebView / 阅读模式——用系统浏览器
- ❌ Windows / Linux 支持——MVP 只 macOS
- ❌ Apple Developer 签名——MVP 阶段用户右键"打开"绕过 Gatekeeper
- ❌ 自动崩溃上报——隐私考虑
- ❌ 网络代理配置——依赖系统代理

---

## 4. 高层架构

```
┌──────────────────────────────────────────────────────────────────┐
│ Tauri App (.dmg，单一可执行包)                                   │
│                                                                  │
│  ┌──────────────────┐  Tauri IPC  ┌────────────────────────────┐ │
│  │ Frontend (Web)   │ ◄─────────► │ Rust Core                  │ │
│  │ React + TS       │             │                            │ │
│  │ Tailwind +       │             │  ┌──────────────────────┐  │ │
│  │ shadcn/ui +      │             │  │ Scheduler (tokio)    │  │ │
│  │ framer-motion    │             │  │ 每源独立 task        │  │ │
│  │                  │             │  └───────┬──────────────┘  │ │
│  │ - NewsList       │             │          │                 │ │
│  │ - SourceTabs     │             │  ┌───────▼──────────────┐  │ │
│  │ - RefreshButton  │             │  │ SourceProvider trait │  │ │
│  │ - SettingsPanel  │             │  │  ├─ HttpProvider     │  │ │
│  │ - StatusBar      │             │  │  │  ├─ HackerNews    │  │ │
│  └──────────────────┘             │  │  │  ├─ Arxiv         │  │ │
│                                   │  │  │  ├─ Kr36          │  │ │
│                                   │  │  │  ├─ AIbase        │  │ │
│                                   │  │  │  └─ AiBotCn       │  │ │
│                                   │  │  └─ (OpencliProvider)│  │ │
│                                   │  │     ↑ S2/S3 时实现   │  │ │
│                                   │  └───────┬──────────────┘  │ │
│                                   │          │                 │ │
│                                   │  ┌───────▼──────────────┐  │ │
│                                   │  │ Storage (rusqlite)   │  │ │
│                                   │  └──────────────────────┘  │ │
│                                   │                            │ │
│                                   │  ┌──────────────────────┐  │ │
│                                   │  │ macOS NSWindow Bridge│  │ │
│                                   │  │ (objc2)              │  │ │
│                                   │  └──────────────────────┘  │ │
│                                   └────────────────────────────┘ │
└──────────────────────────────────────────────────────────────────┘
```

---

## 5. 数据模型（SQLite）

```sql
CREATE TABLE sources (
  id TEXT PRIMARY KEY,              -- 'hackernews', 'arxiv', 'kr36', 'aibase', 'aibotcn'
  name TEXT NOT NULL,
  kind TEXT NOT NULL,               -- 'http' | 'opencli'（MVP 只用 http）
  config_json TEXT,                 -- 各源自定义配置（URL / 关键词）
  enabled INTEGER NOT NULL DEFAULT 1,
  refresh_interval_sec INTEGER NOT NULL DEFAULT 3600,
  last_fetched_at INTEGER,
  last_error TEXT
);

CREATE TABLE news_items (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  source_id TEXT NOT NULL REFERENCES sources(id),
  external_id TEXT NOT NULL,        -- 源原始 ID，用于去重
  title TEXT NOT NULL,
  url TEXT NOT NULL,
  summary TEXT,
  published_at INTEGER NOT NULL,    -- Unix timestamp (seconds)
  fetched_at INTEGER NOT NULL,
  UNIQUE(source_id, external_id)
);
CREATE INDEX idx_news_published ON news_items(published_at DESC);
CREATE INDEX idx_news_source ON news_items(source_id, published_at DESC);

CREATE TABLE settings (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL               -- JSON
);
```

**默认 seed 的 5 个源** 在首次启动时通过 `INSERT OR IGNORE` 写入。

**归档策略（V1 不做）**：不删除历史，估算 5 源 × 20 条/天 × 365 天 ≈ 36K 行/年，SQLite 完全能扛。V2 再加 30 天滚动清理。

---

## 6. Rust 侧核心抽象

### 6.1 SourceProvider trait

```rust
#[async_trait::async_trait]
pub trait SourceProvider: Send + Sync {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;

    /// 返回当前源最新的 N 条（N 由 provider 自定）。
    /// 调度器会用 (source_id, external_id) 做 UPSERT 去重。
    async fn fetch(&self, config: &serde_json::Value) -> Result<Vec<NewsItem>, ProviderError>;
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct NewsItem {
    pub external_id: String,
    pub title: String,
    pub url: String,
    pub summary: Option<String>,
    pub published_at: chrono::DateTime<chrono::Utc>,
}

#[derive(thiserror::Error, Debug)]
pub enum ProviderError {
    #[error("network: {0}")]  Network(#[from] reqwest::Error),
    #[error("parse: {0}")]    Parse(String),
    #[error("rate limit")]    RateLimit,
    #[error("timeout")]       Timeout,
}
```

### 6.2 Provider 注册表

```rust
pub fn registry() -> HashMap<&'static str, Box<dyn SourceProvider>> {
    let mut m = HashMap::new();
    m.insert("hackernews", Box::new(HackerNewsSource) as Box<_>);
    m.insert("arxiv",      Box::new(ArxivSource) as Box<_>);
    m.insert("kr36",       Box::new(Kr36Source) as Box<_>);
    m.insert("aibase",     Box::new(AIbaseSource) as Box<_>);
    m.insert("aibotcn",    Box::new(AiBotCnSource) as Box<_>);
    m
}
```

### 6.3 Scheduler

- 每个 `enabled=1` 的源独立 spawn 一个 `tokio::task`
- 单源失败 → 指数退避（60s → 2min → 4min → ... 上限 30min），成功后重置
- 每成功写入 >0 条，`emit("news_updated", source_id)` 推给前端
- 失败 `emit("source_error", (source_id, msg))`

### 6.4 五个具体 Provider 的策略

| Source | URL / API | 解析 | 备注 |
|---|---|---|---|
| **HackerNews** | `https://hacker-news.firebaseio.com/v0/topstories.json` → 取前 100 → 逐个 `item/{id}.json` | JSON | 正则过滤标题 `AI\|LLM\|GPT\|Claude\|Gemini\|OpenAI\|Anthropic\|DeepSeek\|Llama\|Mistral`，取前 10 |
| **arXiv** | `http://export.arxiv.org/api/query?search_query=cat:cs.AI&sortBy=submittedDate&max_results=20` | Atom XML (`quick-xml`) | 提取 `title` / `abstract` / `published` / `arxiv:id` |
| **36氪 AI** | `https://36kr.com/information/AI` 页面 HTML | `scraper` 选择 article 卡片 | **实施前 spike 验证**；fallback 到 RSS `https://36kr.com/feed` |
| **AIbase Daily** | `https://news.aibase.com/daily` | HTML 解析 | **实施前 spike 验证** |
| **ai-bot.cn** | `https://ai-bot.cn/daily-ai-news/` | HTML 解析 | **实施前 spike 验证** |

**⚠️ 风险**：后 3 个源的抓取路径需要在实施第一天用 `curl` / Playwright 探测，确认 HTML 结构。任一失败可替换为其他 RSS 源（如 Feedly 的 AI 类精选）。

---

## 7. Tauri IPC 接口

### Commands（前端 invoke）

| Command | 入参 | 返回 | 用途 |
|---|---|---|---|
| `get_news` | `{ source_id?: string, limit: number }` | `NewsItem[]` | 列表渲染 |
| `get_sources` | - | `SourceConfig[]` | 设置面板 |
| `update_source` | `{ id, enabled, refresh_interval_sec }` | `()` | 设置保存 |
| `refresh_all` | - | `{ total, succeeded, failed }` | 手动刷新 |
| `refresh_source` | `{ source_id }` | `RefreshResult` | 单源重试 |
| `get_app_settings` | - | `AppSettings` | 读取窗口位置/自启 |
| `update_app_settings` | `AppSettings` | `()` | 保存并立即应用（窗口位置 resize 到新角落、自启 enable/disable） |
| `open_url` | `{ url }` | `()` | 系统浏览器打开 |
| `open_log_dir` | - | `()` | 打开日志目录 |

**AppSettings 结构**：
```ts
interface AppSettings {
  window_corner: 'top-left' | 'top-right' | 'bottom-left' | 'bottom-right';
  autostart: boolean;
  show_in_dock: boolean;         // false → Info.plist LSUIElement 生效，不显示在 Dock/Cmd+Tab
}
```

### Events（Rust → 前端推送）

| Event | Payload | 用途 |
|---|---|---|
| `news_updated` | `source_id: string` | 某源有新条目，前端重查 |
| `source_error` | `{ source_id, error }` | 源失败，状态栏亮红点 |
| `refresh_progress` | `{ completed, total }` | 手动刷新进度条 |

---

## 8. 窗口行为（macOS 桌面部件层）

通过 `objc2` 调原生 NSWindow API：

```rust
use objc2::msg_send;
use objc2_app_kit::NSWindow;

pub fn apply_widget_style(window: &NSWindow) {
    unsafe {
        // 窗口层级：低于普通窗口，高于桌面图标
        // NSNormalWindowLevel = 0；widget 层用 -1
        let _: () = msg_send![window, setLevel: -1i64];

        // 在所有桌面空间可见 + 固定位置不被 mission control 影响
        // NSWindowCollectionBehaviorCanJoinAllSpaces = 1 << 0 = 1
        // NSWindowCollectionBehaviorStationary       = 1 << 4 = 16
        let behavior: u64 = 1 | 16;
        let _: () = msg_send![window, setCollectionBehavior: behavior];

        // 不在 Dock / Cmd+Tab 显示（可选，设置里开）
        // 需要在 Info.plist 设置 LSUIElement
    }
}
```

**Tauri 窗口配置**（`tauri.conf.json`，初始尺寸，启动时根据主屏再 resize 到 1/6）：

```json
{
  "windows": [{
    "label": "main",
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
  }]
}
```

**启动序列**：Rust 侧在 `setup` 钩子里调 `NSScreen.mainScreen.frame` 拿到主屏尺寸 → 按 1/6 算出窗口尺寸 → `window.set_size()` → 按 `app_settings.window_corner` 调 `window.set_position()`（四角之一）→ 再调 `apply_widget_style()`。

---

## 9. 前端架构（React + TypeScript）

### 组件树

```
<App>
  <WindowFrame>                       {/* 毛玻璃外壳 + 拖动区 */}
    <TitleBar>
      <RefreshButton />               {/* 点击触发 invoke('refresh_all') */}
      <SettingsButton />
    </TitleBar>
    <SourceTabs />                    {/* 全部 / HN / arXiv / 36氪 / AIbase / ai-bot */}
    <NewsList>
      <AnimatePresence>
        {items.map(item => <NewsCard key={item.id} {...item} />)}
      </AnimatePresence>
    </NewsList>
    <StatusBar />                     {/* "5 源 · 最后更新 3分钟前" */}
  </WindowFrame>

  {showSettings && <SettingsPanel />} {/* 模态，覆盖主视图 */}
</App>
```

### 状态管理

- **Zustand** 一个全局 store，包含：
  - `items: NewsItem[]`
  - `sources: SourceConfig[]`
  - `selectedSource: string | 'all'`
  - `isRefreshing: boolean`
  - `lastUpdated: Date`
  - `errors: Record<source_id, string>`
- Event 监听在 `App` mount 时注册，收到 `news_updated` 自动重 `invoke('get_news')`

### 关键 hook

```ts
// src/hooks/useNews.ts
export function useNews() {
  const load = useCallback(async () => {
    const items = await invoke<NewsItem[]>('get_news', { limit: 50 });
    store.setItems(items);
  }, []);

  useEffect(() => {
    load();
    const un1 = listen('news_updated', load);
    const un2 = listen<[string, string]>('source_error', ([id, err]) => {
      store.setError(id, err);
    });
    return () => { un1.then(f => f()); un2.then(f => f()); };
  }, [load]);

  return { refresh: () => invoke('refresh_all') };
}
```

---

## 10. 视觉设计（`immersive` 深空变体）

### CSS 变量

```css
:root {
  /* 深空底 */
  --bg-primary: #0c0e14;
  --bg-surface: rgba(255,255,255,0.04);
  --bg-surface-hover: rgba(255,255,255,0.07);
  --border-subtle: rgba(255,255,255,0.08);

  /* 冷光 accent */
  --accent-cyan: #7dd3fc;
  --accent-cyan-glow: rgba(125,211,252,0.4);

  /* 文本 */
  --text-primary: #e4e6eb;
  --text-secondary: #8b92a5;
  --text-tertiary: #5b6374;

  /* 源 badge 色 */
  --source-hn: #ff6600;
  --source-arxiv: #b31b1b;
  --source-kr36: #00cc66;
  --source-aibase: #7c8cff;
  --source-aibotcn: #ff8fa3;

  /* 字体 */
  --font-zh: 'PingFang SC', 'Noto Sans SC', sans-serif;
  --font-en: 'Space Grotesk', 'SF Pro Display', sans-serif;
  --font-mono: 'JetBrains Mono', 'SF Mono', monospace;

  /* 动效 */
  --ease-out-expo: cubic-bezier(0.16, 1, 0.3, 1);
  --dur-fast: 200ms;
  --dur-base: 300ms;
  --dur-slow: 500ms;
}
```

### 卡片样式

```css
.news-card {
  background: var(--bg-surface);
  backdrop-filter: blur(20px);
  -webkit-backdrop-filter: blur(20px);
  border: 1px solid var(--border-subtle);
  border-radius: 16px;
  padding: 16px;
  box-shadow:
    0 20px 60px -15px rgba(0,0,0,0.5),
    inset 0 0 0 1px rgba(255,255,255,0.02);
  transition: all var(--dur-base) var(--ease-out-expo);
}
.news-card:hover {
  background: var(--bg-surface-hover);
  transform: translateY(-2px);
  box-shadow: 0 30px 80px -20px rgba(0,0,0,0.6);
}
```

### 核心动效 4 个

1. **列表 stagger 入场**（刷新后）：
   ```tsx
   <motion.ul variants={{ show: { transition: { staggerChildren: 0.05 } } }}
              initial="hidden" animate="show">
     {items.map(i => (
       <motion.li key={i.id}
         variants={{ hidden: { opacity: 0, y: 20 }, show: { opacity: 1, y: 0 } }}>
         <NewsCard {...i} />
       </motion.li>
     ))}
   </motion.ul>
   ```
2. **卡片 hover 微抬**：CSS 即可（见上）
3. **刷新按钮旋转 + 冷光**：旋转 360° + `box-shadow: 0 0 20px var(--accent-cyan-glow)`
4. **相对时间递增**：`setInterval` 每 60s 重算 "x 分钟前"

### 无障碍

- 必须支持 `prefers-reduced-motion`，此时所有动效降为 0 ms
- 对比度满足 WCAG AA（主文本 `#e4e6eb` on `#0c0e14` 对比度 ~13:1）

---

## 10.5 关键依赖清单（Rust 侧）

| Crate | 用途 |
|---|---|
| `tauri` 2.x | 外壳 |
| `tauri-plugin-autostart` | 开机自启（`update_app_settings` 调其 API） |
| `tauri-plugin-opener` | `open_url` / `open_log_dir` 调用 |
| `tauri-plugin-single-instance` | 避免双开 |
| `tokio` (full) | 异步运行时 |
| `reqwest` (rustls) | HTTP 请求 |
| `scraper` | HTML 解析 |
| `quick-xml` | arXiv Atom 解析 |
| `rusqlite` (bundled) | SQLite（不用 tauri-plugin-sql，直接控制 DAO 层） |
| `serde` / `serde_json` | 序列化 |
| `chrono` | 时间戳 |
| `tracing` / `tracing-subscriber` / `tracing-appender` | 日志 |
| `thiserror` / `anyhow` | 错误处理 |
| `async-trait` | SourceProvider trait |
| `objc2` / `objc2-app-kit` | NSWindow 桥接 |

**前端侧依赖**：React 19 · TypeScript 5 · Vite 6 · Tailwind 3 · shadcn/ui · framer-motion 11 · zustand · `@tauri-apps/api` · `@tauri-apps/plugin-autostart` · `@tauri-apps/plugin-opener`

---

## 11. 错误处理

| 错误类型 | 处理 | 用户感知 |
|---|---|---|
| 单源网络失败 | 记 `last_error`，退避重试 | 状态栏该源红点 + tooltip |
| 单源解析失败 | 同上 | 同上 |
| 全部源失败 | 状态栏显示"离线" | 明显 |
| DB 写入失败 | 重建连接 1 次，仍失败则弹窗 | 弹窗提示"数据库损坏" |
| 启动时 DB 不存在 | 自动创建 + seed | 无感 |
| NSWindow 桥接失败 | 降级为普通窗口 + 日志 | 窗口能用，但不是部件层 |

---

## 12. 日志

- 库：`tracing` + `tracing-appender`
- 路径：`~/Library/Logs/news-widget/app.log`
- 滚动：按天，保留 7 天
- 设置面板有"打开日志目录"按钮

---

## 13. 测试策略

| 层 | 工具 | 覆盖 |
|---|---|---|
| Rust 单测 | `cargo test` | 每个 Provider 的 parse（用 `tests/fixtures/` 下 HTML/JSON） |
| Rust 集成 | `cargo test --test integration` | DB 去重、scheduler 退避（mock clock with `tokio::time::pause`） |
| 前端单测 | `vitest` | NewsCard / RefreshButton / Zustand store |
| E2E | 手动 | MVP 不上 Playwright；打包后装一遍跑 1 周 |

关键 fixture：`tests/fixtures/hackernews_response.json`、`arxiv_response.xml`、`aibase_page.html`、`aibotcn_page.html`、`kr36_page.html`。

---

## 14. 打包与分发

- **产物**：`NewsWidget_0.1.0_universal.dmg`（macOS arm64 + x86_64 通用）
- **工具**：`cargo tauri build`
- **签名**：MVP 不签，用户首次右键"打开"绕过 Gatekeeper（README 说明）
- **图标**：从 1024×1024 PNG 用 `cargo tauri icon` 生成
- **包体积目标**：< 15 MB

---

## 15. CI（GitHub Actions）

**`.github/workflows/ci.yml`**（PR 触发）：
```yaml
name: CI
on: [pull_request]
jobs:
  rust:
    runs-on: macos-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - run: cd src-tauri && cargo fmt --check
      - run: cd src-tauri && cargo clippy -- -D warnings
      - run: cd src-tauri && cargo test
  frontend:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: pnpm/action-setup@v3
      - run: pnpm install --frozen-lockfile
      - run: pnpm lint
      - run: pnpm test
```

**`.github/workflows/release.yml`**（`v*` tag 触发）：构建 `.dmg` + 发 Release。

---

## 16. 项目结构

```
news-widget/
├─ src-tauri/
│  ├─ src/
│  │  ├─ main.rs
│  │  ├─ commands.rs
│  │  ├─ db/ { mod.rs, migrations.rs, queries.rs }
│  │  ├─ providers/ { mod.rs, hackernews.rs, arxiv.rs, kr36.rs, aibase.rs, aibotcn.rs }
│  │  ├─ scheduler.rs
│  │  └─ macos_window.rs
│  ├─ Cargo.toml
│  ├─ tauri.conf.json
│  └─ tests/ { fixtures/, integration/ }
├─ src/
│  ├─ main.tsx
│  ├─ App.tsx
│  ├─ components/ { NewsCard, NewsList, SourceTabs, RefreshButton, StatusBar, SettingsPanel }
│  ├─ hooks/ { useNews.ts }
│  ├─ store.ts
│  ├─ lib/tauri.ts
│  └─ index.css
├─ package.json · tsconfig.json · tailwind.config.js
├─ .github/workflows/ { ci.yml, release.yml }
├─ docs/superpowers/specs/2026-05-04-news-widget-s1-design.md
└─ README.md
```

---

## 17. 实施里程碑（粗颗粒度，细化交给 writing-plans）

| M | 内容 | 验收 |
|---|---|---|
| M0 | 抓取可行性 spike | 3 个 HTML 源都能拿到数据（curl + scraper 原型） |
| M1 | Tauri 壳 + NSWindow 桥接 + SQLite | 空窗口能出现在桌面部件层，DB schema 建好 |
| M2 | 5 个 Provider + Scheduler | `cargo test` 全绿；手动 `refresh_all` 填充 DB |
| M3 | 前端列表 + 刷新按钮 + 基本样式 | 能看到新闻流，点击打开浏览器 |
| M4 | 动画 + 设置面板 + 状态栏 | 视觉完成，动画流畅 |
| M5 | 错误处理 + 日志 + 容错 | 单源挂掉不影响其他源 |
| M6 | 打包 `.dmg` + CI + README | 能在另一台 Mac 装上并运行 |

---

## 18. 已知风险 & 缓解

| 风险 | 概率 | 影响 | 缓解 |
|---|---|---|---|
| AIbase / ai-bot.cn / 36氪 HTML 改版 | 高 | 单源失效 | Provider 隔离，状态栏提示；测试 fixture 化方便快速修 |
| macOS 主要版本升级导致 NSWindow API 行为变 | 低 | 窗口层级失效 | 降级逻辑，弹窗提示更新 |
| backdrop-filter 在桌面部件层有性能问题 | 中 | 卡顿 | 实施 M4 实测，卡则退化为半透明纯色 |
| 5 源同时 refresh 触发对方限流 | 低 | 暂时抓不到 | 退避策略 + 每源频率错开 |
| Tauri 版本升级破坏 API | 低 | 构建失败 | 锁定 `Cargo.lock` + `pnpm-lock.yaml` |

---

## 19. 范围外但要预留的

- **OpencliProvider**：trait 已预留，S2/S3 时实现，主流程不改
- **WindowPosition 自定义**：V1 只支持"左上/右上"，V2 再做拖动
- **多语言**：V1 中文，V2 再考虑英文
- **主题切换**：immersive 只做深色，V2 加浅色

---

## 20. 验收清单（V1 完成 = 全部通过）

- [ ] macOS `.dmg` 能装在另一台 Mac 上直接跑
- [ ] 窗口出现在桌面部件层（被所有其他窗口覆盖、桌面可见）
- [ ] 5 个源都能至少拉到一次数据
- [ ] 单源失败不影响其他源
- [ ] 手动刷新按钮工作，卡片 stagger 动画流畅
- [ ] 点击条目打开系统浏览器
- [ ] 设置面板能改源开关和频率，改动立即生效
- [ ] 重启应用后，之前拉的数据还在（SQLite 持久化正常）
- [ ] 状态栏显示"最后更新 N 分钟前"且每分钟递增
- [ ] `cargo test` 和 `pnpm test` 全绿
- [ ] README 能指导一个新用户装起来
