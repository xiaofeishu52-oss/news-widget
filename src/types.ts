// Mirrors `src-tauri/src/db/queries.rs` StoredNewsItem + SourceConfig.
// Keep field names identical; serde serialises snake_case so the JS side
// sees the same shape.

export interface NewsItem {
  id: number;
  source_id: string;
  external_id: string;
  title: string;
  url: string;
  summary: string | null;
  /**
   * Unix seconds. **Nullable**: 3 of 5 sources (kr36 / aibase / aibotcn)
   * expose no per-item timestamp, so the UI must fall back to
   * `fetched_at` when rendering relative times.
   */
  published_at: number | null;
  fetched_at: number;
}

export interface SourceConfig {
  id: string;
  name: string;
  kind: string;
  config_json: string;
  enabled: boolean;
  refresh_interval_sec: number;
  last_fetched_at: number | null;
  last_error: string | null;
}

export interface RefreshResult {
  total: number;
  succeeded: number;
  failed: number;
}

export type SourceId =
  | "hackernews"
  | "arxiv"
  | "kr36"
  | "aibase"
  | "aibotcn"
  | "hfpapers";

export type WindowCorner =
  | "top-center"
  | "top-left"
  | "top-right"
  | "bottom-left"
  | "bottom-right";

export interface AppSettings {
  window_corner: WindowCorner;
  autostart: boolean;
}
