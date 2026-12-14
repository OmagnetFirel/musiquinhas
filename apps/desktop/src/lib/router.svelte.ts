import type { ScreenId } from "./nav";
import { api, hasBackend } from "./ipc";

/**
 * Screens that play sound. The audio engine is not started at launch (idle memory, see
 * docs/adr/0017); opening one of these warms it up so the first note is not delayed.
 */
const AUDIBLE: ReadonlySet<ScreenId> = new Set([
  "player",
  "practice",
  "chart",
  "theory",
  "settings",
]);

class Router {
  current = $state<ScreenId>("library");

  go(id: ScreenId): void {
    this.current = id;
    if (AUDIBLE.has(id) && hasBackend()) void api.warmupAudio().catch(() => {});
  }
}

export const router = new Router();
