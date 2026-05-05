import { create } from "zustand";
import type { NewsItem, SourceConfig, AppSettings } from "./types";
import { api } from "./lib/tauri";

interface State {
  items: NewsItem[];
  sources: SourceConfig[];
  selectedSource: string | "all";
  isRefreshing: boolean;
  refreshProgress: { completed: number; total: number } | null;
  errors: Record<string, string>;
  lastUpdated: number | null; // Unix seconds
  appSettings: AppSettings | null;

  loadNews: () => Promise<void>;
  loadSources: () => Promise<void>;
  refreshAll: () => Promise<void>;
  setSelectedSource: (id: string | "all") => void;
  setError: (sourceId: string, error: string) => void;
  clearError: (sourceId: string) => void;
  setRefreshProgress: (completed: number, total: number) => void;
  loadAppSettings: () => Promise<void>;
  updateAppSettings: (next: AppSettings) => Promise<void>;
}

export const useStore = create<State>((set, get) => ({
  items: [],
  sources: [],
  selectedSource: "all",
  isRefreshing: false,
  refreshProgress: null,
  errors: {},
  lastUpdated: null,
  appSettings: null,

  loadNews: async () => {
    const { selectedSource } = get();
    const items = await api.getNews(
      selectedSource === "all" ? undefined : selectedSource,
      50,
    );
    set({ items, lastUpdated: Math.floor(Date.now() / 1000) });
  },

  loadSources: async () => {
    const sources = await api.getSources();
    set({ sources });
  },

  refreshAll: async () => {
    set({ isRefreshing: true, refreshProgress: { completed: 0, total: 0 } });
    try {
      await api.refreshAll();
      // After the Rust side emits news_updated we'll reload anyway, but
      // do it once explicitly so the user sees the fresh list even when
      // no new rows landed.
      await get().loadNews();
      await get().loadSources();
    } finally {
      set({ isRefreshing: false, refreshProgress: null });
    }
  },

  setSelectedSource: (id) => {
    set({ selectedSource: id });
    void get().loadNews();
  },

  setError: (sourceId, error) =>
    set((s) => ({ errors: { ...s.errors, [sourceId]: error } })),

  clearError: (sourceId) =>
    set((s) => {
      const next = { ...s.errors };
      delete next[sourceId];
      return { errors: next };
    }),

  setRefreshProgress: (completed, total) =>
    set({ refreshProgress: { completed, total } }),

  loadAppSettings: async () => {
    const appSettings = await api.getAppSettings();
    set({ appSettings });
  },

  updateAppSettings: async (next) => {
    await api.updateAppSettings(next);
    // Re-read so we reflect whatever the backend normalised / persisted
    // (e.g. if it canonicalises an unknown corner to "top-center").
    await get().loadAppSettings();
  },
}));
