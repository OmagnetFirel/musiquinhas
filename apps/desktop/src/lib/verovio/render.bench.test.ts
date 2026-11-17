/**
 * Render budget check: a 2-page score must engrave (layout + all SVG pages) in < 300 ms
 * once Verovio is warm. Runs in Node's V8, the same engine family as WebView2.
 */
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import createVerovioModule from "verovio/wasm";
import { VerovioToolkit } from "verovio/esm";

const xml = readFileSync(
  new URL("../../../../../fixtures/musicxml/ode-to-joy.musicxml", import.meta.url),
  "utf8",
);

describe("verovio render budget", () => {
  it("renders the 2-page fixture in under 300 ms", { timeout: 60_000 }, async () => {
    const tk = new VerovioToolkit(await createVerovioModule());
    const options = {
      font: "Leland",
      pageWidth: 2200,
      pageHeight: 2970,
      scale: 40,
      breaks: "auto" as const,
      footer: "none" as const,
      svgViewBox: true,
      xmlIdSeed: 1,
    };
    const run = () => {
      tk.setOptions(options);
      const t0 = performance.now();
      tk.loadData(xml);
      const pages = tk.getPageCount();
      for (let p = 1; p <= pages; p++) tk.renderToSVG(p);
      return { pages, ms: performance.now() - t0 };
    };
    run(); // warm-up (JIT), as the app does at startup
    const runs = [run(), run(), run()];
    const best = Math.min(...runs.map((r) => r.ms));
    console.log(`pages=${runs[0]!.pages} runs=${runs.map((r) => r.ms.toFixed(0)).join("/")} ms`);
    expect(runs[0]!.pages).toBe(2);
    expect(best).toBeLessThan(300);
  });
});
