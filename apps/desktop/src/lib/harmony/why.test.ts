import { describe, expect, it } from "vitest";
import { explain } from "./why";
import type { HarmonyWhy } from "../ipc";

const why: HarmonyWhy = {
  key: "C",
  degree: "V7",
  function: "dominant",
  relation: "diatonic",
  support: [
    { pc: 7, name: "G", role: "root", share: 0.5 },
    { pc: 11, name: "B", role: "third", share: 0.25 },
  ],
  fit: 0.75,
  motion: "fifth_down",
  substitution: { kind: "tritone", from: "G7" },
};

describe("explain", () => {
  it("puts the codes into words", () => {
    const w = explain(why);
    expect(w.degree).toBe("V7 em C");
    expect(w.function).toContain("dominante");
    expect(w.support).toEqual([
      { name: "G", role: "fundamental", pct: 50 },
      { name: "B", role: "terça", pct: 25 },
    ]);
    expect(w.fit).toBe("75% da melodia neste trecho são notas do acorde");
    expect(w.motion).toContain("quinta");
    expect(w.substitution).toContain("Substituto de trítono de G7");
  });

  it("transposes every name it shows", () => {
    const w = explain(why, 2);
    expect(w.degree).toBe("V7 em D");
    expect(w.support[0]!.name).toBe("A");
    expect(w.substitution).toContain("de A7");
  });

  it("score chords have no melody analysis", () => {
    const w = explain({ ...why, support: [], fit: -1, motion: null, substitution: null });
    expect(w.fit).toBeNull();
    expect(w.substitution).toBeNull();
    expect(explain(undefined).degree).toBeNull();
  });
});
