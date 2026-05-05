import clsx from "clsx";
import { useStore } from "../store";

export function RefreshButton() {
  const isRefreshing = useStore((s) => s.isRefreshing);
  const refresh = useStore((s) => s.refreshAll);

  return (
    <button
      onClick={() => {
        void refresh();
      }}
      disabled={isRefreshing}
      className={clsx(
        "w-7 h-7 rounded-full flex items-center justify-center",
        "bg-bg-surface hover:bg-bg-surface-hover",
        "border border-subtle",
        "text-text-secondary hover:text-accent-cyan",
        "transition-colors duration-200",
        isRefreshing && "animate-spin",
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
    <svg
      width="14"
      height="14"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M3 12a9 9 0 0 1 15-6.7L21 8" />
      <path d="M21 3v5h-5" />
      <path d="M21 12a9 9 0 0 1-15 6.7L3 16" />
      <path d="M3 21v-5h5" />
    </svg>
  );
}
