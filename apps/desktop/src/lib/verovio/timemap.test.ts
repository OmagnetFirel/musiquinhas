import { describe, expect, it } from "vitest";
import { buildTimeline, entryAt, measureBounds, nextOnset, onsetAt } from "./timemap";

const raw = [
  { tstamp: 0, qstamp: 0, on: ["a", "bass"], measureOn: "m1" },
  { tstamp: 500, qstamp: 1, on: ["b"], off: ["a"] },
  { tstamp: 1000, qstamp: 2, off: ["b"] }, // rest in the melody
  { tstamp: 2000, qstamp: 4, on: ["c"], off: ["bass"], measureOn: "m2" },
  { tstamp: 2000, qstamp: 4, on: ["d"] }, // same instant, separate entry
  { tstamp: 4000, qstamp: 8, off: ["c", "d"] },
];

describe("timeline", () => {
  const t = buildTimeline(raw);

  it("tracks sounding notes and merges simultaneous entries", () => {
    expect(t.entries.map((e) => e.q)).toEqual([0, 1, 2, 4, 8]);
    expect(t.entries[1]!.active.sort()).toEqual(["b", "bass"]);
    expect(t.entries[2]!.active).toEqual(["bass"]);
    expect(t.entries[3]!.on).toEqual(["c", "d"]);
    expect(t.entries[4]!.active).toEqual([]);
  });

  it("finds entries and onsets by position", () => {
    expect(entryAt(t.entries, -1)).toBe(-1);
    expect(entryAt(t.entries, 0)).toBe(0);
    expect(entryAt(t.entries, 2.5)).toBe(2);
    expect(onsetAt(t.entries, 2.5)).toBe(1); // entry 2 has no onset
    expect(nextOnset(t.entries, 1)).toBe(3);
    expect(nextOnset(t.entries, 3)).toBe(-1);
  });

  it("knows first onsets and measure bounds", () => {
    expect(t.firstOnset.get("c")).toBe(4);
    expect(measureBounds(t, 3)).toEqual({ start: 0, end: 4 });
    expect(measureBounds(t, 5)).toEqual({ start: 4, end: 8 });
  });
});
