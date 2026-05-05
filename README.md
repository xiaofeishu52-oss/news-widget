# News Widget

AI 新闻桌面部件 — 一个常驻 macOS 桌面的小窗，聚合 5 个权威 AI 新闻源，自动刷新。

![platform](https://img.shields.io/badge/platform-macOS-lightgrey)
![status](https://img.shields.io/badge/status-S1%20MVP-orange)

## 功能

- 🪟 **macOS 桌面部件层**：在所有窗口之后、壁纸之上（NSWindow level=-1），不占 Cmd+Tab，不抢焦点
- 📰 **5 个聚合源**：HackerNews · arXiv cs.AI · 36氪 AI · AIbase Daily · ai-bot.cn
- 🔄 **每源独立调度**：默认 1h，arXiv 24h，AIbase 2h；失败指数退避（60s → 30min 封顶）
- 🔗 点击标题 → 系统浏览器打开原文
- ⚙️ 设置面板：源开关 / 频率 / 窗口位置（5 角）/ 开机自启 / 打开日志目录
- 🌌 视觉：immersive 深空风格，毛玻璃 + 冷青光 accent
- 🛡️ Provider panic 隔离 + DB 锁中毒退避，单源失败不影响其他源

## 安装（用户）

1. 从 [Releases](../../releases) 下载最新 `.dmg`
2. 双击挂载，把 `News Widget.app` 拖到 `/Applications`
3. **首次启动**：在 `Applications` 里右键 → "打开" → "仍要打开"
   （绕过 Gatekeeper，因为本应用未做 Apple 公证签名）
4. 窗口默认出现在屏幕**上方居中**，距顶 16pt。在设置面板里可改成左上 / 右上 / 左下 / 右下

> 应用只在你本机运行，不上传任何数据。所有抓取通过 HTTPS 直接访问公开数据源。

### 数据存放

- 数据库：`~/Library/Application Support/com.zhangapple.news-widget/news.sqlite`
- 日志：`~/Library/Logs/news-widget/app.log.<date>`（每日 rotation）

卸载：删除 `Applications/News Widget.app` + 上述两个目录即可。

## 开发（开发者）

依赖：macOS · Xcode CLT · Rust 1.75+ · Node 20+ · pnpm 9+

```bash
git clone <this-repo>
cd news-widget
pnpm install
pnpm tauri dev
```

构建 `.dmg`：

```bash
pnpm tauri build
# 产物: src-tauri/target/release/bundle/dmg/News Widget_<ver>_aarch64.dmg
```

跑测试：

```bash
# Rust: 38 个单元/集成测试覆盖 providers / db / scheduler
( cd src-tauri && cargo test )

# 前端类型检查
pnpm tsc --noEmit
```

## 架构

```
Tauri 2 (Rust + React 19 + TypeScript)
├─ Rust core (src-tauri/src)
│  ├─ providers/      5 个 SourceProvider 实现 + AI 关键词过滤
│  ├─ scheduler.rs    每源独立 tokio task，指数退避 + panic 隔离
│  ├─ db/             SQLite (rusqlite, WAL)，去重 + 状态持久化
│  ├─ commands.rs     IPC handlers（前端通过 invoke 调用）
│  ├─ logging.rs      tracing → 每日 rotation 文件
│  └─ macos_window.rs NSWindow 桌面部件层桥接（objc2）
└─ React frontend (src)
   ├─ App.tsx, store.ts (Zustand)
   └─ components/     NewsCard / NewsList / SourceTabs / StatusBar / SettingsPanel / TitleBar / RefreshButton
```

详细设计 / 实施计划：

- [`docs/superpowers/specs/2026-05-04-news-widget-s1-design.md`](docs/superpowers/specs/2026-05-04-news-widget-s1-design.md)
- [`docs/superpowers/plans/2026-05-04-news-widget-s1-implementation.md`](docs/superpowers/plans/2026-05-04-news-widget-s1-implementation.md)
- M0 spike report: [`docs/superpowers/specs/2026-05-04-m0-spike-report.md`](docs/superpowers/specs/2026-05-04-m0-spike-report.md)

## 数据源

| 源 | 接口 | 默认频率 | 备注 |
|---|---|---|---|
| HackerNews | Firebase API + 关键词过滤 | 1h | `gpt`/`claude`/`llm`/`anthropic`/... |
| arXiv cs.AI | Atom XML | 24h | 优先 PDF 链接 |
| 36氪 AI | SSR HTML | 1h | `div.information-flow-item` 选择器 |
| AIbase Daily | HTML | 2h | `a[href*='/daily/']` |
| ai-bot.cn | HTML（强制 UTF-8） | 1h | external_id = sha1(title|url)[:16] |

## 路线图

- ✅ **S1 (current)**: MVP 桌面部件
- 🚧 **S2**: 选条目 → LLM 生成文章 + 配图（素材池）
- 🔮 **S3**: 一键填充到「人人都是产品经理」/ 小红书发布草稿（**不做全自动发布**，合规原因）

## 已知限制

- 仅支持 macOS（NSWindow 桥接是 mac 专属）
- 应用未签名 / 公证，首次启动需绕过 Gatekeeper
- 部分国内源可能因网站改版而失效；fixture-driven 测试可快速诊断
- 不抓需要登录的源（Twitter / 小红书 / 抖音不在 S1 范围）

## License

MIT

