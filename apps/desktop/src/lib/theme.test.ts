import { describe, expect, it } from "vitest";
import { loadPreference, nextPreference, resolveTheme } from "./theme";

describe("theme", () => {
  it("resolves system preference", () => {
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
    expect(resolveTheme("light", true)).toBe("light");
    expect(resolveTheme("dark", false)).toBe("dark");
  });

  it("cycles system → light → dark → system", () => {
    expect(nextPreference("system")).toBe("light");
    expect(nextPreference("light")).toBe("dark");
    expect(nextPreference("dark")).toBe("system");
  });

  it("falls back to system on garbage or broken storage", () => {
    expect(loadPreference({ getItem: () => "purple" })).toBe("system");
    expect(
      loadPreference({
        getItem: () => {
          throw new Error("denied");
        },
      }),
    ).toBe("system");
    expect(loadPreference({ getItem: () => "dark" })).toBe("dark");
  });
});
