import clsx from "clsx";
import { useStore } from "../store";

const TABS = [
  { id: "all", label: "全部" },
  { id: "hackernews", label: "HN" },
  { id: "arxiv", label: "arXiv" },
  { id: "kr36", label: "36氪" },
  { id: "aibase", label: "AIbase" },
  { id: "aibotcn", label: "ai-bot" },
  { id: "hfpapers", label: "Papers" },
] as const;

export function SourceTabs() {
  const selected = useStore((s) => s.selectedSource);
  const setSelected = useStore((s) => s.setSelectedSource);

  return (
    <nav className="flex gap-1 px-3 py-2 overflow-x-auto no-scrollbar select-none shrink-0">
      {TABS.map((tab) => (
        <button
          key={tab.id}
          onClick={() => setSelected(tab.id)}
          className={clsx(
            "px-2.5 py-1 text-[11px] rounded-full font-mono whitespace-nowrap",
            "border transition-all duration-200",
            selected === tab.id
              ? "bg-accent-cyan/10 border-accent-cyan/40 text-accent-cyan"
              : "bg-bg-surface border-subtle text-text-secondary hover:bg-bg-surface-hover",
          )}
        >
          {tab.label}
        </button>
      ))}
    </nav>
  );
}
