/**
 * "刚刚 / N 分钟前 / N 小时前 / N 天前" formatter.
 *
 * @param unixSec  Unix seconds. Must not be null — the caller is expected
 *                 to fall back to `fetched_at` for timestamp-less sources
 *                 before calling.
 * @param now      Optional "current time" in ms (injected by NewsList so
 *                 all cards share a single tick baseline).
 */
export function relativeTime(unixSec: number, now = Date.now()): string {
  const diff = Math.max(0, now / 1000 - unixSec);
  if (diff < 60) return "刚刚";
  if (diff < 3600) return `${Math.floor(diff / 60)} 分钟前`;
  if (diff < 86400) return `${Math.floor(diff / 3600)} 小时前`;
  return `${Math.floor(diff / 86400)} 天前`;
}

// Matches the `source.*` palette defined in tailwind.config.js.
export const SOURCE_BADGE_CLASS: Record<string, string> = {
  hackernews: "text-source-hn",
  arxiv: "text-source-arxiv",
  kr36: "text-source-kr36",
  aibase: "text-source-aibase",
  aibotcn: "text-source-aibotcn",
  hfpapers: "text-source-hfpapers",
};

export function sourceLabel(id: string): string {
  switch (id) {
    case "hackernews":
      return "HN";
    case "arxiv":
      return "arXiv";
    case "kr36":
      return "36氪";
    case "aibase":
      return "AIbase";
    case "aibotcn":
      return "ai-bot";
    case "hfpapers":
      return "HF Papers";
    default:
      return id;
  }
}
