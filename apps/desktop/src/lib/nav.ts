import type { MessageKey } from "./i18n";

export type ScreenId =
  | "library"
  | "import"
  | "review"
  | "player"
  | "chart"
  | "practice"
  | "metrics"
  | "theory"
  | "settings";

export interface NavEntry {
  id: ScreenId;
  label: MessageKey;
  /** Phase in which the screen becomes functional. */
  phase: number;
}

export const NAV: NavEntry[] = [
  { id: "library", label: "nav.library", phase: 1 },
  { id: "import", label: "nav.import", phase: 2 },
  { id: "review", label: "nav.review", phase: 2 },
  { id: "player", label: "nav.player", phase: 1 },
  { id: "practice", label: "nav.practice", phase: 4 },
  { id: "metrics", label: "nav.metrics", phase: 5 },
  { id: "theory", label: "nav.theory", phase: 6 },
  { id: "settings", label: "nav.settings", phase: 1 },
];

/** Screens implemented so far (others show a "coming in phase N" placeholder). */
export const READY: ReadonlySet<ScreenId> = new Set([
  "library",
  "import",
  "review",
  "player",
  "practice",
  "metrics",
  "theory",
  "settings",
]);
