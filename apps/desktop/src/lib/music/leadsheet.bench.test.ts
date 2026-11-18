/** Lead sheet → accompaniment chords, end to end through Verovio (MEI + timemap). */
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { DOMParser } from "linkedom";
import createVerovioModule from "verovio/wasm";
import { VerovioToolkit } from "verovio/esm";
import { leadSheetHarmony } from "./chords";

(globalThis as Record<string, unknown>).DOMParser ??= DOMParser;

describe("lead sheet harmony", () => {
  it("reads every chord symbol of the fixture in playback order", { timeout: 60_000 }, async () => {
    const xml = readFileSync(
      new URL("../../../../../fixtures/musicxml/ode-lead-sheet.musicxml", import.meta.url),
      "utf8",
    );
    const tk = new VerovioToolkit(await createVerovioModule());
    tk.setOptions({ xmlIdSeed: 1 });
    tk.loadData(xml);
    const ppq = 120;
    const bar = 4 * ppq;
    const ev = leadSheetHarmony(tk.getMEI(), tk.renderToTimemap({ includeMeasures: true }), ppq);
    // 16 bars, 3 of them with two chords.
    expect(ev.length).toBe(19);
    expect(ev.slice(0, 4).map((e) => e.symbol)).toEqual(["C", "G", "C", "G7"]);
    expect(ev[1]!.tick).toBe(bar);
    // Bar 8 has "G7 C": the C starts on beat 3.
    const bar8 = ev.filter((e) => e.tick >= 7 * bar && e.tick < 8 * bar);
    expect(bar8.map((e) => [e.symbol, e.tick - 7 * bar])).toEqual([
      ["G7", 0],
      ["C", 2 * ppq],
    ]);
    expect(ev.at(-1)!.tick + ev.at(-1)!.ticks).toBe(16 * bar);
  });
});
