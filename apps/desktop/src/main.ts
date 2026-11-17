import "./app.css";
import { mount } from "svelte";
import App from "./App.svelte";

const target = document.getElementById("app");
if (!target) throw new Error("#app not found");

// Dev-only hook for manual/automated UI checks in a plain browser (no Tauri backend).
if (import.meta.env.DEV) {
  void Promise.all([import("./lib/player.svelte"), import("./lib/router.svelte")]).then(([p, r]) =>
    Object.assign(window, { __mq: { player: p.player, router: r.router } }),
  );
}

export default mount(App, { target });
