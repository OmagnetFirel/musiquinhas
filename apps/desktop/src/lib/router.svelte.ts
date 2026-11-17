import type { ScreenId } from "./nav";

class Router {
  current = $state<ScreenId>("library");

  go(id: ScreenId): void {
    this.current = id;
  }
}

export const router = new Router();
