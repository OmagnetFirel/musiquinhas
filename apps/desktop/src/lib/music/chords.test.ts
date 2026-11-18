import { beforeAll, describe, expect, it } from "vitest";
import { DOMParser as LDOMParser } from "linkedom";
import { chartTimeline, eventAt, leadSheetHarmony, transposeSymbol } from "./chords";

beforeAll(() => {
  (globalThis as Record<string, unknown>).DOMParser ??= LDOMParser;
});

describe("transposeSymbol", () => {
  it("moves root and bass, keeps the quality", () => {
    expect(transposeSymbol("C", 2)).toBe("D");
    expect(transposeSymbol("Eb°", 1)).toBe("E°");
    expect(transposeSymbol("D7/F#", -1)).toBe("Db7/F");
    expect(transposeSymbol("Am7(b5)", 3)).toBe("Cm7(b5)");
    expect(transposeSymbol("Bb7M", 0)).toBe("Bb7M");
    expect(transposeSymbol("??", 2)).toBe("??");
  });
});

describe("chart timeline", () => {
  it("lays chords end to end in meter units", () => {
    const ref = { section: 0, line: 0, chord: 0 };
    const tl = chartTimeline(
      [
        { symbol: "C", beats: 2, ref },
        { symbol: "F", beats: 2, ref },
        { symbol: "G", beats: 4, ref },
      ],
      480,
      [2, 4],
    );
    expect(tl.map((e) => [e.tick, e.ticks])).toEqual([
      [0, 960],
      [960, 960],
      [1920, 1920],
    ]);
    expect(eventAt(tl, 0)).toBe(0);
    expect(eventAt(tl, 1919)).toBe(1);
    expect(eventAt(tl, 5000)).toBe(2);
    expect(eventAt(tl, -1)).toBe(-1);
  });
});

describe("lead sheet harmony", () => {
  const mei = `<mei xmlns="http://www.music-encoding.org/ns/mei"><music><body><mdiv><score>
    <scoreDef meter.count="4" meter.unit="4"/>
    <section>
      <measure xml:id="m1"><harm tstamp="1">Am</harm><harm tstamp="3">G</harm></measure>
      <measure xml:id="m2"><harm tstamp="1">F</harm></measure>
    </section></score></mdiv></body></music></mei>`;

  it("places chords by beat and follows repeats in the timemap", () => {
    // m1, m2, then m1 again (repeat).
    const tm = [
      { tstamp: 0, qstamp: 0, measureOn: "m1" },
      { tstamp: 1, qstamp: 4, measureOn: "m2" },
      { tstamp: 2, qstamp: 8, measureOn: "m1" },
      { tstamp: 3, qstamp: 12 },
    ];
    const ev = leadSheetHarmony(mei, tm, 120);
    expect(ev.map((e) => [e.symbol, e.tick, e.ticks])).toEqual([
      ["Am", 0, 240],
      ["G", 240, 240],
      ["F", 480, 480],
      ["Am", 960, 240],
      ["G", 1200, 240],
    ]);
  });
});
