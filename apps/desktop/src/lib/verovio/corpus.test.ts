/**
 * "Imports and plays from start to end": every OMR result written by the corpus test
 * (`reports/omr/*.mxl`, see crates/import/tests/corpus.rs) must load in Verovio and
 * produce MIDI with notes covering the whole score. Skips when the corpus was not run.
 */
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import createVerovioModule from "verovio/wasm";
import { VerovioToolkit } from "verovio/esm";

const dir = new URL("../../../../../reports/omr/", import.meta.url);
const files = existsSync(dir) ? readdirSync(dir).filter((f) => f.endsWith(".mxl")) : [];

function noteOns(midi: Uint8Array): number {
  let n = 0;
  for (let i = 0; i < midi.length - 2; i++) {
    if ((midi[i]! & 0xf0) === 0x90 && midi[i + 1]! < 128 && midi[i + 2]! > 0 && midi[i + 2]! < 128)
      n++;
  }
  return n;
}

describe.skipIf(files.length === 0)("OMR results play end to end", () => {
  it.each(files)("%s", { timeout: 60_000 }, async (file) => {
    const tk = new VerovioToolkit(await createVerovioModule());
    tk.setOptions({ xmlIdSeed: 1 });
    const bytes = readFileSync(new URL(file, dir));
    expect(
      tk.loadZipDataBuffer(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.length)),
    ).toBeTruthy();
    expect(tk.getPageCount()).toBeGreaterThan(0);
    const midi = Uint8Array.from(atob(tk.renderToMIDI()), (c) => c.charCodeAt(0));
    expect(noteOns(midi)).toBeGreaterThan(10);
    const tm = tk.renderToTimemap({ includeMeasures: true });
    const measures = tm.filter((e) => e.measureOn).length;
    expect(measures).toBeGreaterThan(3);
    expect(tm.at(-1)!.tstamp).toBeGreaterThan(5000); // more than a few seconds of music
  });
});

describe.skipIf(!files.some((f) => /bella|world/.test(f)))(
  "lead sheets feed the accompaniment",
  () => {
    it.each(files.filter((f) => /bella|world/.test(f)))("%s", { timeout: 60_000 }, async (file) => {
      const { DOMParser } = await import("linkedom");
      (globalThis as Record<string, unknown>).DOMParser ??= DOMParser;
      const { leadSheetHarmony } = await import("../music/chords");
      const tk = new VerovioToolkit(await createVerovioModule());
      tk.setOptions({ xmlIdSeed: 1 });
      const bytes = readFileSync(new URL(file, dir));
      tk.loadZipDataBuffer(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.length));
      const events = leadSheetHarmony(
        tk.getMEI(),
        tk.renderToTimemap({ includeMeasures: true }),
        120,
      );
      console.log(file, events.map((e) => e.symbol).join(" "));
      expect(events.length).toBeGreaterThan(2);
      // Contiguous, increasing timeline.
      for (let i = 1; i < events.length; i++) {
        expect(events[i]!.tick).toBe(events[i - 1]!.tick + events[i - 1]!.ticks);
      }
    });
  },
);

/** Vector readings (`reports/vector/*.musicxml`, docs/adr/0023): same bar, plus chords. */
const vectorDir = new URL("../../../../../reports/vector/", import.meta.url);
const vectorFiles = existsSync(vectorDir)
  ? readdirSync(vectorDir).filter((f) => f.endsWith(".musicxml"))
  : [];

describe.skipIf(vectorFiles.length === 0)("vector readings play end to end", () => {
  it.each(vectorFiles)("%s", { timeout: 60_000 }, async (file) => {
    const tk = new VerovioToolkit(await createVerovioModule());
    tk.setOptions({ xmlIdSeed: 1 });
    expect(tk.loadData(readFileSync(new URL(file, vectorDir), "utf8"))).toBeTruthy();
    expect(tk.getPageCount()).toBeGreaterThan(0);
    const midi = Uint8Array.from(atob(tk.renderToMIDI()), (c) => c.charCodeAt(0));
    expect(noteOns(midi)).toBeGreaterThan(50);
    const tm = tk.renderToTimemap({ includeMeasures: true });
    expect(tm.at(-1)!.tstamp).toBeGreaterThan(20_000);
    if (/world/.test(file)) {
      const { DOMParser } = await import("linkedom");
      (globalThis as Record<string, unknown>).DOMParser ??= DOMParser;
      const { leadSheetHarmony } = await import("../music/chords");
      const events = leadSheetHarmony(tk.getMEI(), tm, 120);
      expect(events.map((e) => e.symbol).slice(0, 4)).toEqual(["Em7", "Am7", "Em7", "E7♭9"]);
    }
  });
});
