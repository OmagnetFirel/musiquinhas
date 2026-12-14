import { describe, expect, it } from "vitest";
import { hasHands, selectHand } from "./hands";

describe("selectHand", () => {
  const staves = ["1", "2"];
  const tracks = [3, 4];

  it("practices the whole part with both hands", () => {
    expect(selectHand(staves, tracks, "both")).toEqual({ staves, tracks });
  });

  it("picks the upper staff and its track for the right hand", () => {
    expect(selectHand(staves, tracks, "upper")).toEqual({ staves: ["1"], tracks: [3] });
  });

  it("picks the lowest staff for the left hand", () => {
    expect(selectHand(["1", "2", "3"], [0, 1, 2], "lower")).toEqual({
      staves: ["3"],
      tracks: [2],
    });
  });

  it("falls back to the whole part when staves and tracks do not line up", () => {
    expect(selectHand(staves, [7], "upper")).toEqual({ staves, tracks: [7] });
    expect(selectHand(["1"], [7], "lower")).toEqual({ staves: ["1"], tracks: [7] });
  });

  it("offers the choice only for multi-staff parts", () => {
    expect(hasHands([1])).toBe(false);
    expect(hasHands([1, 2])).toBe(true);
  });
});
