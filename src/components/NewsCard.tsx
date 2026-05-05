import type { MouseEvent } from "react";
import clsx from "clsx";
import type { NewsItem } from "../types";
import { relativeTime, SOURCE_BADGE_CLASS, sourceLabel } from "../lib/format";
import { api } from "../lib/tauri";

interface Props {
  item: NewsItem;
  /** Shared "now" baseline lifted to NewsList so all cards tick together. */
  now: number;
}

export function NewsCard({ item, now }: Props) {
  const onClick = (e: MouseEvent<HTMLAnchorElement>) => {
    e.preventDefault();
    api.openUrl(item.url).catch((err) => console.error("open_url failed:", err));
  };

  // published_at is null for 3 of 5 sources — spec §5 mandates falling
  // back to fetched_at so those items still render a relative time.
  const ts = item.published_at ?? item.fetched_at;

  return (
    <a
      href={item.url}
      onClick={onClick}
      className={clsx(
        "block backdrop-blur-xl bg-bg-surface",
        "border border-subtle rounded-2xl p-3",
        "shadow-[0_20px_60px_-15px_rgba(0,0,0,0.5),inset_0_0_0_1px_rgba(255,255,255,0.02)]",
        "hover:bg-bg-surface-hover hover:-translate-y-0.5",
        "hover:shadow-[0_30px_80px_-20px_rgba(0,0,0,0.6)]",
        "transition-all duration-300 ease-out-expo cursor-pointer",
        "no-underline",
      )}
    >
      <div className="flex items-center gap-2 mb-1.5">
        <span
          className={clsx(
            "text-[10px] uppercase tracking-wider font-mono",
            SOURCE_BADGE_CLASS[item.source_id] ?? "text-text-tertiary",
          )}
        >
          {sourceLabel(item.source_id)}
        </span>
        <span className="text-[10px] text-text-tertiary font-mono">
          {relativeTime(ts, now)}
        </span>
      </div>
      <h3 className="text-[13px] leading-relaxed text-text-primary font-medium line-clamp-3">
        {item.title}
      </h3>
    </a>
  );
}
