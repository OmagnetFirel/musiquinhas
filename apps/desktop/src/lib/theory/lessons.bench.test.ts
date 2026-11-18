/**
 * Every staff example (ABC) in the bundled lessons engraves with Verovio, has notes and
 * produces MIDI for the preview player. Durations are checked against the time signature.
 */
import { describe, expect, it } from "vitest";
import createVerovioModule from "verovio/wasm";
import { VerovioToolkit } from "verovio/esm";
import { LESSONS } from "./lesson";

const examples = LESSONS.flatMap((l) =>
  l.segments.flatMap((s, i) =>
    s.kind === "component" && s.name === "pauta" ? [{ id: `${l.id}#${i}`, abc: s.body }] : [],
  ),
);

/** Sum of note/rest lengths per bar must match M: (in units of L:). */
function barsAreFull(abc: string): string[] {
  const m = /^M:(\d+)\/(\d+)/m.exec(abc)!;
  const l = /^L:1\/(\d+)/m.exec(abc)!;
  const target = (Number(m[1]) / Number(m[2])) * Number(l[1]);
  const body = abc
    .split("\n")
    .filter((x) => !/^[A-Z]:/.test(x))
    .join(" ");
  const bad: string[] = [];
  body
    .split(/\|\]?/)
    .map((b) => b.trim())
    .filter(Boolean)
    .forEach((bar, i) => {
      let sum = 0;
      for (const t of bar.matchAll(/[_^=]*[A-Ga-gz][,']*(\d*)(\/?)(\d*)-?/g)) {
        const num = t[1] ? Number(t[1]) : 1;
        const den = t[2] ? (t[3] ? Number(t[3]) : 2) : 1;
        sum += num / den;
      }
      if (Math.abs(sum - target) > 1e-9) bad.push(`bar ${i + 1}: ${sum} ≠ ${target} (${bar})`);
    });
  return bad;
}

describe("lesson staff examples", () => {
  it("there are examples to check", () => {
    expect(examples.length).toBeGreaterThanOrEqual(8);
  });

  it("every example engraves and plays", { timeout: 60_000 }, async () => {
    const tk = new VerovioToolkit(await createVerovioModule());
    tk.setOptions({ adjustPageWidth: true, header: "none", footer: "none" });
    for (const ex of examples) {
      expect(tk.loadData(ex.abc), `${ex.id}: ${tk.getLog()}`).toBeTruthy();
      const svg = tk.renderToSVG(1);
      expect(svg, ex.id).toContain("<svg");
      expect((svg.match(/class="note"/g) ?? []).length, `${ex.id} notes`).toBeGreaterThan(2);
      expect(tk.renderToMIDI().length, `${ex.id} midi`).toBeGreaterThan(40);
    }
  });

  for (const ex of examples) {
    it(`${ex.id}: every bar is full`, () => {
      expect(barsAreFull(ex.abc)).toEqual([]);
    });
  }
});
