import "./app.css";
import { mount } from "svelte";
import App from "./App.svelte";

const target = document.getElementById("app");
if (!target) throw new Error("#app not found");

// Dev-only hook for manual/automated UI checks in a plain browser (no Tauri backend).
if (import.meta.env.DEV) {
  void Promise.all([
    import("./lib/player.svelte"),
    import("./lib/router.svelte"),
    import("./lib/review.svelte"),
    import("./lib/chart.svelte"),
    import("./lib/practice.svelte"),
  ]).then(([p, r, rv, c, pr]) =>
    Object.assign(window, {
      __mq: {
        player: p.player,
        router: r.router,
        review: rv.review,
        chart: c.chartStore,
        practice: pr.practice,
      },
    }),
  );
}

export default mount(App, { target });
