import { useEffect, useState } from "react";
import { motion, AnimatePresence } from "framer-motion";
import { useStore } from "../store";
import { api } from "../lib/tauri";
import type { SourceConfig, AppSettings, WindowCorner } from "../types";

interface Props {
  open: boolean;
  onClose: () => void;
}

const FREQ_OPTIONS = [
  { value: 600, label: "10 分钟" },
  { value: 1800, label: "30 分钟" },
  { value: 3600, label: "1 小时" },
  { value: 7200, label: "2 小时" },
  { value: 21600, label: "6 小时" },
  { value: 86400, label: "1 天" },
];

const CORNER_OPTIONS: { value: WindowCorner; label: string }[] = [
  { value: "top-center", label: "上·中" },
  { value: "top-left", label: "左上" },
  { value: "top-right", label: "右上" },
  { value: "bottom-left", label: "左下" },
  { value: "bottom-right", label: "右下" },
];

const DEFAULT_APP_SETTINGS: AppSettings = {
  window_corner: "top-center",
  autostart: false,
};

export function SettingsPanel({ open, onClose }: Props) {
  const sources = useStore((s) => s.sources);
  const loadSources = useStore((s) => s.loadSources);
  const appSettings = useStore((s) => s.appSettings);
  const updateAppSettings = useStore((s) => s.updateAppSettings);
  const [draft, setDraft] = useState<SourceConfig[]>([]);
  const [appDraft, setAppDraft] = useState<AppSettings>(DEFAULT_APP_SETTINGS);

  // Snapshot **only** when the panel opens — not when the underlying
  // store mutates. The plan's [open, sources] deps would clobber the
  // user's in-progress edits if the scheduler emits news_updated and
  // we trigger loadSources mid-edit. The user's draft wins until save
  // or cancel.
  useEffect(() => {
    if (open) {
      const s = useStore.getState();
      setDraft(s.sources);
      setAppDraft(s.appSettings ?? DEFAULT_APP_SETTINGS);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  const updateLocal = (id: string, patch: Partial<SourceConfig>) => {
    setDraft((d) => d.map((s) => (s.id === id ? { ...s, ...patch } : s)));
  };

  const save = async () => {
    for (const s of draft) {
      const orig = sources.find((o) => o.id === s.id);
      if (!orig) continue;
      if (
        orig.enabled !== s.enabled ||
        orig.refresh_interval_sec !== s.refresh_interval_sec
      ) {
        await api.updateSource(s.id, s.enabled, s.refresh_interval_sec);
      }
    }
    // Only hit the app-settings endpoint when something actually changed,
    // so we don't needlessly bounce the LaunchAgent registration.
    if (
      !appSettings ||
      appSettings.window_corner !== appDraft.window_corner ||
      appSettings.autostart !== appDraft.autostart
    ) {
      await updateAppSettings(appDraft);
    }
    await loadSources();
    onClose();
  };

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.2 }}
          className="absolute inset-0 z-10 bg-bg-primary/85 backdrop-blur-2xl flex flex-col rounded-2xl"
        >
          <header className="flex items-center justify-between px-3 py-2 border-b border-subtle">
            <span className="text-[11px] uppercase tracking-wider font-mono text-text-secondary">
              设置
            </span>
            <button
              onClick={onClose}
              className="text-text-secondary hover:text-text-primary text-sm w-6 h-6 flex items-center justify-center rounded-full hover:bg-bg-surface-hover"
              aria-label="关闭"
            >
              ✕
            </button>
          </header>
          <div className="flex-1 overflow-y-auto no-scrollbar p-3 flex flex-col gap-3">
            <AppSection draft={appDraft} onChange={setAppDraft} />
            <div className="text-[10px] uppercase tracking-wider font-mono text-text-tertiary px-1">
              数据源
            </div>
            {draft.map((src) => (
              <SourceRow
                key={src.id}
                src={src}
                onChange={(p) => updateLocal(src.id, p)}
              />
            ))}
          </div>
          <footer className="px-3 py-2 border-t border-subtle flex justify-end gap-2">
            <button
              onClick={onClose}
              className="px-3 py-1 text-[11px] rounded-full border border-subtle text-text-secondary hover:bg-bg-surface-hover"
            >
              取消
            </button>
            <button
              onClick={() => {
                void save();
              }}
              className="px-3 py-1 text-[11px] rounded-full bg-accent-cyan/20 border border-accent-cyan/50 text-accent-cyan hover:bg-accent-cyan/30"
            >
              保存
            </button>
          </footer>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

function AppSection({
  draft,
  onChange,
}: {
  draft: AppSettings;
  onChange: (next: AppSettings) => void;
}) {
  return (
    <div className="bg-bg-surface border border-subtle rounded-xl p-3 flex flex-col gap-2">
      <span className="text-[10px] uppercase tracking-wider font-mono text-text-tertiary">
        应用
      </span>
      <label className="flex items-center justify-between text-[12px] text-text-primary">
        <span>窗口位置</span>
        <select
          value={draft.window_corner}
          onChange={(e) =>
            onChange({ ...draft, window_corner: e.target.value as WindowCorner })
          }
          className="bg-bg-primary border border-subtle rounded-md px-2 py-1 text-[11px] font-mono text-text-secondary"
        >
          {CORNER_OPTIONS.map((o) => (
            <option key={o.value} value={o.value}>
              {o.label}
            </option>
          ))}
        </select>
      </label>
      <label className="flex items-center justify-between text-[12px] text-text-primary">
        <span>开机自启</span>
        <Toggle
          checked={draft.autostart}
          onChange={(v) => onChange({ ...draft, autostart: v })}
        />
      </label>
      <button
        onClick={() => {
          // Fire-and-forget; failures here are non-actionable for the
          // user (Finder is either reachable or it isn't).
          void api.openLogDir();
        }}
        className="self-start mt-1 px-3 py-1 text-[11px] rounded-full border border-subtle text-text-secondary hover:bg-bg-surface-hover"
      >
        打开日志目录
      </button>
    </div>
  );
}

function SourceRow({
  src,
  onChange,
}: {
  src: SourceConfig;
  onChange: (p: Partial<SourceConfig>) => void;
}) {
  return (
    <div className="bg-bg-surface border border-subtle rounded-xl p-3 flex flex-col gap-2">
      <div className="flex items-center justify-between">
        <span className="text-[12px] text-text-primary font-medium">
          {src.name}
        </span>
        <Toggle
          checked={src.enabled}
          onChange={(v) => onChange({ enabled: v })}
        />
      </div>
      <select
        value={src.refresh_interval_sec}
        onChange={(e) =>
          onChange({ refresh_interval_sec: Number(e.target.value) })
        }
        disabled={!src.enabled}
        className="bg-bg-primary border border-subtle rounded-md px-2 py-1 text-[11px] font-mono text-text-secondary disabled:opacity-50"
      >
        {FREQ_OPTIONS.map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </select>
      {src.last_error && (
        <span className="text-[10px] text-source-arxiv">⚠ {src.last_error}</span>
      )}
    </div>
  );
}

function Toggle({
  checked,
  onChange,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
}) {
  return (
    <button
      onClick={() => onChange(!checked)}
      className={`w-9 h-5 rounded-full transition-colors ${checked ? "bg-accent-cyan/60" : "bg-bg-surface-hover"}`}
      aria-label={checked ? "禁用" : "启用"}
    >
      <span
        className={`block w-4 h-4 rounded-full bg-white shadow transform transition-transform ${checked ? "translate-x-4" : "translate-x-0.5"}`}
      />
    </button>
  );
}
