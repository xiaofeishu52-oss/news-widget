import { RefreshButton } from "./RefreshButton";

interface Props {
  onSettings: () => void;
}

// data-tauri-drag-region marks the header as a drag handle so the user
// can grab anywhere in this row to reposition the borderless window.
export function TitleBar({ onSettings }: Props) {
  return (
    <header
      className="flex items-center justify-between px-3 py-2 select-none"
      data-tauri-drag-region
    >
      <div className="flex items-center gap-2 pointer-events-none">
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
      <circle cx="12" cy="12" r="3" />
      <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" />
    </svg>
  );
}
