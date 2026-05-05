import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { NewsItem, SourceConfig, RefreshResult, AppSettings } from "../types";

// IPC client. All invoke names match #[tauri::command] functions in
// src-tauri/src/commands.rs, and parameter names use camelCase on the JS
// side (Tauri auto-translates to snake_case for Rust).
export const api = {
  getNews: (sourceId?: string, limit = 50) =>
    invoke<NewsItem[]>("get_news", { sourceId, limit }),

  getSources: () => invoke<SourceConfig[]>("get_sources"),

  updateSource: (id: string, enabled: boolean, refreshIntervalSec: number) =>
    invoke<void>("update_source", { id, enabled, refreshIntervalSec }),

  refreshAll: () => invoke<RefreshResult>("refresh_all"),

  openUrl: (url: string) => invoke<void>("open_url", { url }),

  openLogDir: () => invoke<void>("open_log_dir"),

  getAppSettings: () => invoke<AppSettings>("get_app_settings"),

  updateAppSettings: (settings: AppSettings) =>
    invoke<void>("update_app_settings", { settings }),
};

// Event subscribers — return the unlisten promise so the caller can dispose.
export const events = {
  onNewsUpdated: (cb: (sourceId: string) => void): Promise<UnlistenFn> =>
    listen<string>("news_updated", (e) => cb(e.payload)),

  onSourceError: (cb: (sourceId: string, error: string) => void): Promise<UnlistenFn> =>
    listen<[string, string]>("source_error", (e) => cb(e.payload[0], e.payload[1])),

  onRefreshProgress: (cb: (completed: number, total: number) => void): Promise<UnlistenFn> =>
    listen<[number, number]>("refresh_progress", (e) => cb(e.payload[0], e.payload[1])),
};
