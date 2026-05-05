import { useEffect, useState } from "react";
import { useStore } from "../store";
import { NewsCard } from "./NewsCard";

export function NewsList() {
  const items = useStore((s) => s.items);
  // Lift the "now" baseline so every card formats relative time against
  // the same instant — and we only re-render once a minute, not 50×.
  const [now, setNow] = useState(Date.now());

  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 60_000);
    return () => clearInterval(t);
  }, []);

  if (items.length === 0) {
    return (
      <div className="flex items-center justify-center h-full text-text-tertiary text-sm">
        暂无新闻 · 等待首次抓取...
      </div>
    );
  }

  return (
    <ul className="flex flex-col gap-2 px-3 pb-3 overflow-y-auto h-full no-scrollbar">
      {items.map((item) => (
        <li key={item.id}>
          <NewsCard item={item} now={now} />
        </li>
      ))}
    </ul>
  );
}
