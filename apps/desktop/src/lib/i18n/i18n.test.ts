import { describe, expect, it } from "vitest";
import { t } from "./index";

describe("i18n", () => {
  it("looks up nested keys and interpolates", () => {
    expect(t("nav.library")).toBe("Biblioteca");
    expect(t("library.count", { n: 3 })).toBe("3 partituras");
  });
});
