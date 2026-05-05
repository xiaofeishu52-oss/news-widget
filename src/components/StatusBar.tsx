import { useEffect, useState } from "react";
import clsx from "clsx";
import { useStore } from "../store";
import { relativeTime } from "../lib/format";

export function StatusBar() {
  const sources = useStore((s) => s.sources);
  const errors = useStore((s) => s.errors);
  const lastUpdated = useStore((s) => s.lastUpdated);
  const refreshProgress = useStore((s) => s.refreshProgress);

  // 30s tick is enough — the relative-time bucket spans minutes/hours.
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 30_000);
    return () => clearInterval(t);
  }, []);

  const enabled = sources.filter((s) => s.enabled);
  const errorCount = enabled.filter((s) => !!errors[s.id]).length;
  const okCount = enabled.length - errorCount;

  return (
    <footer className="flex items-center justify-between px-3 py-1.5 border-t border-subtle text-[10px] font-mono text-text-tertiary select-none shrink-0">
      <div className="flex items-center gap-1.5">
        {enabled.map((src) => {
          const hasError = !!errors[src.id];
          return (
            <span
              key={src.id}
              title={hasError ? `${src.name}: ${errors[src.id]}` : `${src.name} 正常`}
              className={clsx(
                "w-1.5 h-1.5 rounded-full",
                // Green when healthy, red when there's an error. Reuse the
                // source palette tokens so the dots stay on-brand.
                hasError ? "bg-source-arxiv" : "bg-source-kr36",
              )}
            />
          );
        })}
        <span className="ml-1">
          {refreshProgress
            ? `正在刷新 ${refreshProgress.completed}/${refreshProgress.total}`
            : `${okCount}/${enabled.length} 正常`}
        </span>
      </div>
      <div>
        {lastUpdated ? `更新于 ${relativeTime(lastUpdated, now)}` : "尚未更新"}
      </div>
    </footer>
  );
}
