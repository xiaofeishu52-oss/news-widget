import { useEffect, useState } from "react";
import { motion, AnimatePresence } from "framer-motion";
import { useStore } from "../store";
import { NewsCard } from "./NewsCard";

// 40ms gap between each card; the same Variants object is reused on
// every refresh because the parent <ul> gets a new `key` each time.
const containerVariants = {
  hidden: { transition: { staggerChildren: 0.04, staggerDirection: -1 } },
  show: { transition: { staggerChildren: 0.04, delayChildren: 0.05 } },
};

const itemVariants = {
  hidden: { opacity: 0, y: 16, filter: "blur(4px)" },
  show: {
    opacity: 1,
    y: 0,
    filter: "blur(0px)",
    transition: { duration: 0.4, ease: [0.16, 1, 0.3, 1] as const },
  },
};

export function NewsList() {
  const items = useStore((s) => s.items);
  const isRefreshing = useStore((s) => s.isRefreshing);
  const [now, setNow] = useState(Date.now());

  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 60_000);
    return () => clearInterval(t);
  }, []);

  if (items.length === 0) {
    return (
      <div className="flex items-center justify-center h-full text-text-tertiary text-sm">
        {isRefreshing ? "正在抓取最新内容..." : "暂无新闻 · 等待首次抓取..."}
      </div>
    );
  }

  // Bumping the key on every refresh causes <motion.ul> to remount, which
  // re-runs the stagger entrance. We hash by length + first item id so a
  // pure no-op reload (same content) doesn't trigger an animation flash.
  const animKey = `${items.length}-${items[0]?.id ?? 0}`;

  return (
    <motion.ul
      key={animKey}
      variants={containerVariants}
      initial="hidden"
      animate="show"
      className="flex flex-col gap-2 px-3 pb-3 overflow-y-auto h-full no-scrollbar"
    >
      <AnimatePresence>
        {items.map((item) => (
          <motion.li key={item.id} variants={itemVariants} layout>
            <NewsCard item={item} now={now} />
          </motion.li>
        ))}
      </AnimatePresence>
    </motion.ul>
  );
}
