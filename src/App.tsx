import { useEffect, useState } from "react";
import { useStore } from "./store";
import { events } from "./lib/tauri";
import { TitleBar } from "./components/TitleBar";
import { SourceTabs } from "./components/SourceTabs";
import { NewsList } from "./components/NewsList";
import { StatusBar } from "./components/StatusBar";
import { SettingsPanel } from "./components/SettingsPanel";

export default function App() {
  const loadNews = useStore((s) => s.loadNews);
  const loadSources = useStore((s) => s.loadSources);
  const loadAppSettings = useStore((s) => s.loadAppSettings);
  const [showSettings, setShowSettings] = useState(false);

  useEffect(() => {
    void loadSources();
    void loadNews();
    void loadAppSettings();

    // Subscribe once; tear down on unmount.
    const unlisteners: Array<Promise<() => void>> = [
      events.onNewsUpdated((sid) => {
        // A successful fetch clears any stale error indicator for the
        // source — without this the StatusBar dot would stay red forever
        // after the first failure.
        useStore.getState().clearError(sid);
        void loadNews();
      }),
      events.onSourceError((sid, msg) => {
        console.warn(`[source ${sid}] ${msg}`);
        useStore.getState().setError(sid, msg);
      }),
      events.onRefreshProgress((c, t) =>
        useStore.getState().setRefreshProgress(c, t),
      ),
    ];

    return () => {
      unlisteners.forEach((p) => {
        void p.then((unlisten) => unlisten());
      });
    };
  }, [loadNews, loadSources, loadAppSettings]);

  return (
    <div className="relative h-full flex flex-col bg-bg-primary/60 backdrop-blur-3xl rounded-2xl border border-subtle overflow-hidden">
      <TitleBar onSettings={() => setShowSettings(true)} />
      <SourceTabs />
      <div className="flex-1 min-h-0">
        <NewsList />
      </div>
      <StatusBar />
      <SettingsPanel
        open={showSettings}
        onClose={() => setShowSettings(false)}
      />
    </div>
  );
}
