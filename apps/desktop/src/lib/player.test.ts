import { describe, expect, it } from "vitest";
import { formatTime, groupParts } from "./player.svelte";

describe("player helpers", () => {
  it("groups staves of the same part", () => {
    const parts = groupParts({
      ppq: 120,
      endTick: 0,
      durationMs: 0,
      bpm: 100,
      meter: [4, 4],
      tracks: [
        { index: 0, name: "Flauta", channel: 0, program: 73 },
        { index: 1, name: "Piano", channel: 1, program: 0 },
        { index: 2, name: "Piano", channel: 2, program: 0 },
      ],
    });
    expect(parts.map((p) => [p.name, p.tracks])).toEqual([
      ["Flauta", [0]],
      ["Piano", [1, 2]],
    ]);
  });

  it("formats durations", () => {
    expect(formatTime(0)).toBe("0:00");
    expect(formatTime(65_400)).toBe("1:05");
  });
});
