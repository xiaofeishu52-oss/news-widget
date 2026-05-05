/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        bg: {
          primary: "#0c0e14",
          surface: "rgba(255,255,255,0.04)",
          "surface-hover": "rgba(255,255,255,0.07)",
        },
        accent: {
          cyan: "#7dd3fc",
          "cyan-glow": "rgba(125,211,252,0.4)",
        },
        text: {
          primary: "#e4e6eb",
          secondary: "#8b92a5",
          tertiary: "#5b6374",
        },
        source: {
          hn: "#ff6600",
          arxiv: "#b31b1b",
          kr36: "#00cc66",
          aibase: "#7c8cff",
          aibotcn: "#ff8fa3",
          // HF brand yellow, slightly desaturated to sit on dark theme.
          hfpapers: "#ffd76a",
        },
      },
      fontFamily: {
        zh: ['"PingFang SC"', '"Noto Sans SC"', "sans-serif"],
        en: ['"Space Grotesk"', '"SF Pro Display"', "sans-serif"],
        mono: ['"JetBrains Mono"', '"SF Mono"', "monospace"],
      },
      transitionTimingFunction: {
        "out-expo": "cubic-bezier(0.16, 1, 0.3, 1)",
      },
      borderColor: {
        subtle: "rgba(255,255,255,0.08)",
      },
    },
  },
  plugins: [],
};

