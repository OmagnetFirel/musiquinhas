import type { Config } from "tailwindcss";

/**
 * Semantic colors only. Every value points at a CSS custom property defined in
 * src/styles/tokens.css, so themes switch without touching components.
 * Components must never use raw hex values.
 */
const v = (name: string) => `var(--${name})`;

export default {
  content: ["./index.html", "./src/**/*.{svelte,ts}"],
  theme: {
    extend: {
      colors: {
        surface: {
          DEFAULT: v("surface-0"),
          0: v("surface-0"),
          1: v("surface-1"),
          2: v("surface-2"),
        },
        border: v("border"),
        ink: { DEFAULT: v("ink"), 2: v("ink-2"), muted: v("ink-muted") },
        brand: { DEFAULT: v("brand"), on: v("on-brand") },
        brass: { DEFAULT: v("accent-brass"), text: v("accent-brass-text") },
        nav: {
          bg: v("nav-bg"),
          item: v("nav-item"),
          hover: v("nav-item-hover"),
          "active-bg": v("nav-item-active-bg"),
          "active-fg": v("nav-item-active-fg"),
        },
        btn: {
          "primary-bg": v("btn-primary-bg"),
          "primary-fg": v("btn-primary-fg"),
          "primary-hover": v("btn-primary-hover"),
          "secondary-bg": v("btn-secondary-bg"),
          "secondary-border": v("btn-secondary-border"),
          "secondary-fg": v("btn-secondary-fg"),
          "ghost-fg": v("btn-ghost-fg"),
          "ghost-hover": v("btn-ghost-hover"),
          "danger-bg": v("btn-danger-bg"),
          "danger-fg": v("btn-danger-fg"),
        },
        input: { bg: v("input-bg"), border: v("input-border") },
        card: { bg: v("card-bg"), border: v("card-border") },
        chip: {
          "good-bg": v("chip-good-bg"),
          "good-fg": v("chip-good-fg"),
          "warning-bg": v("chip-warning-bg"),
          "warning-fg": v("chip-warning-fg"),
        },
        player: {
          bg: v("player-bg"),
          fg: v("player-fg"),
          border: v("player-border"),
          play: v("player-play"),
          progress: v("player-progress"),
          track: v("player-track"),
        },
        tooltip: { bg: v("tooltip-bg"), fg: v("tooltip-fg") },
        fn: { tonic: v("fn-tonic"), subdominant: v("fn-subdominant"), dominant: v("fn-dominant") },
        good: v("good"),
        warning: v("warning"),
        critical: v("critical"),
        heat: { 0: v("heat-0"), 1: v("heat-1"), 2: v("heat-2"), 3: v("heat-3"), 4: v("heat-4") },
      },
      fontFamily: {
        display: ['"Fraunces Variable"', "Fraunces", "Georgia", "serif"],
        sans: ['"Inter Variable"', "Inter", "system-ui", "sans-serif"],
      },
      fontSize: {
        xs: ["12px", { lineHeight: "1.5" }],
        sm: ["14px", { lineHeight: "1.5" }],
        base: ["16px", { lineHeight: "1.5" }],
        lg: ["20px", { lineHeight: "1.15" }],
        xl: ["24px", { lineHeight: "1.15" }],
        "2xl": ["32px", { lineHeight: "1.15" }],
        "3xl": ["44px", { lineHeight: "1.15" }],
      },
      borderRadius: { input: "6px", card: "10px", pill: "999px" },
      boxShadow: { card: "var(--shadow-card)" },
      transitionTimingFunction: { out: "var(--ease-out)" },
      transitionDuration: { fast: "150ms", base: "200ms", slow: "250ms" },
    },
  },
} satisfies Config;
