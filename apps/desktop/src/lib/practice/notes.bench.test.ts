/** Expected notes for practice, through Verovio, on the Bella Ciao and Ode fixtures. */
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { DOMParser } from "linkedom";
import createVerovioModule from "verovio/wasm";
import { VerovioToolkit } from "verovio/esm";
import { expectedNotes, partStaves } from "./notes";

(globalThis as Record<string, unknown>).DOMParser ??= DOMParser;

const fixture = (name: string) =>
  readFileSync(new URL(`../../../../../fixtures/musicxml/${name}`, import.meta.url), "utf8");

describe("practice notes", () => {
  it(
    "Bella Ciao: 80 melody notes with pitches, repeats expanded",
    { timeout: 60_000 },
    async () => {
      const tk = new VerovioToolkit(await createVerovioModule());
      tk.setOptions({ xmlIdSeed: 1 });
      tk.loadData(fixture("bella-ciao.musicxml"));
      const mei = tk.getMEI();
      const tm = tk.renderToTimemap({ includeMeasures: true });
      const parts = partStaves(
        new DOMParser().parseFromString(mei, "text/xml") as unknown as Document,
      );
      expect(parts).toEqual([{ name: "Melodia", staves: ["1"] }]);
      const notes = expectedNotes(mei, tm, ["1"], 120);
      expect(notes.length).toBe(80);
      // Pickup E4 A4 B4, then C5.
      expect(notes.slice(0, 4).map((n) => n.pitch)).toEqual([64, 69, 71, 72]);
      expect(notes[0]!.tick).toBe(60); // after an eighth rest
      // Measure numbers follow the engraving; the repeat plays the same measures again.
      expect(notes[0]!.measure).toBeLessThanOrEqual(1);
      expect(new Set(notes.map((n) => n.measure)).size).toBeLessThan(notes.length / 2);
      expect(Math.max(...notes.map((n) => n.measure))).toBeGreaterThan(8);
      expect(expectedNotes(mei, tm, ["1"], 120, 2)[0]!.pitch).toBe(66);
    },
  );

  it("Ode: piano part spans two staves; flute part is separate", { timeout: 60_000 }, async () => {
    const tk = new VerovioToolkit(await createVerovioModule());
    tk.setOptions({ xmlIdSeed: 1 });
    tk.loadData(fixture("ode-to-joy.musicxml"));
    const parts = partStaves(
      new DOMParser().parseFromString(tk.getMEI(), "text/xml") as unknown as Document,
    );
    expect(parts.map((p) => [p.name, p.staves])).toEqual([
      ["Flauta", ["1"]],
      ["Piano", ["2", "3"]],
    ]);
  });
});
