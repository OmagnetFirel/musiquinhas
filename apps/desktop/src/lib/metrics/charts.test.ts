import { describe, expect, it } from "vitest";
import type { MetricsOverview, ScoreMetrics } from "../ipc";
import {
  heatmapOption,
  passagesOption,
  perScoreOption,
  tempoOption,
  weakest,
  weeklyOption,
  type Palette,
} from "./charts";
import { eachDay, fmtMinutes, fmtSessions, parseDate } from "./format";

// Stand-in token values: every color in an option must be one of these.
const P: Palette = {
  brand: "tok-brand",
  ink: "tok-ink",
  ink2: "tok-ink2",
  inkMuted: "tok-muted",
  border: "tok-border",
  cardBg: "tok-card",
  tooltipBg: "tok-tip-bg",
  tooltipFg: "tok-tip-fg",
  heat: ["tok-h0", "tok-h1", "tok-h2", "tok-h3", "tok-h4"],
  font: "Inter",
  reducedMotion: false,
};

const overview: MetricsOverview = {
  today: "2026-11-18",
  from: "2025-11-24",
  days: [
    { date: "2026-11-10", minutes: 20, sessions: 1, level: 2 },
    { date: "2026-11-17", minutes: 75, sessions: 2, level: 4 },
  ],
  weeks: [
    { start: "2026-11-09", minutes: 20 },
    { start: "2026-11-16", minutes: 75 },
  ],
  scores: [
    { scoreId: "a", minutes: 75, sessions: 2, last: "2026-11-17" },
    { scoreId: "b", minutes: 20, sessions: 1, last: "2026-11-10" },
  ],
  totals: { minutes: 95, sessions: 3, days: 2, scores: 2 },
  milestones: [],
};

const score: ScoreMetrics = {
  scoreId: "a",
  minutes: 75,
  sessions: 2,
  tempo: [
    { date: "2026-11-10", bpm: 72, accuracy: 0.7 },
    { date: "2026-11-17", bpm: 118, accuracy: null },
  ],
  targetBpm: 120,
  firstBpm: 72,
  bestBpm: 118,
  passages: [
    { from: 1, to: 4, judged: 20, right: 19, accuracy: 0.95 },
    { from: 5, to: 8, judged: 20, right: 12, accuracy: 0.6 },
    { from: 9, to: 10, judged: 10, right: 8, accuracy: 0.8 },
  ],
  passageSessions: 2,
  milestones: [],
};

/** Every string under a `color`-like key. */
function colors(o: unknown, out: string[] = []): string[] {
  if (Array.isArray(o)) o.forEach((x) => colors(x, out));
  else if (o && typeof o === "object") {
    for (const [k, v] of Object.entries(o)) {
      if (/color$/i.test(k) && typeof v === "string") out.push(v);
      else colors(v, out);
    }
  }
  return out;
}

const tokens = new Set<string>([
  ...Object.values(P).filter((v): v is string => typeof v === "string"),
  ...P.heat,
  "transparent",
]);

// eslint-disable-next-line @typescript-eslint/no-explicit-any
const fmt = (o: any, params: unknown): string => o.tooltip.formatter(params);

describe("metrics charts", () => {
  it("formats durations, sessions and dates", () => {
    expect(fmtMinutes(45)).toBe("45 min");
    expect(fmtMinutes(135)).toBe("2 h 15 min");
    expect(fmtMinutes(120)).toBe("2 h");
    expect(fmtSessions(1)).toBe("1 sessão");
    expect(fmtSessions(3)).toBe("3 sessões");
    expect(parseDate("2026-03-01").getDate()).toBe(1);
    expect(eachDay("2026-02-27", "2026-03-02")).toEqual([
      "2026-02-27",
      "2026-02-28",
      "2026-03-01",
      "2026-03-02",
    ]);
  });

  it("only uses theme tokens for colors", () => {
    const titles = new Map([["a", "Bella Ciao"]]);
    for (const o of [
      heatmapOption(overview, P),
      weeklyOption(overview, P),
      perScoreOption(overview, titles, P),
      tempoOption(score, P),
      passagesOption(score, P),
    ]) {
      const used = colors(o);
      expect(used.length).toBeGreaterThan(0);
      expect(used.filter((c) => !tokens.has(c))).toEqual([]);
    }
  });

  it("heatmap: one cell per day of the year, four violet levels plus none", () => {
    const o = heatmapOption(overview, P);
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const data = (o.series as any)[0].data as [string, number, number, number][];
    expect(data.length).toBe(eachDay(overview.from, overview.today).length);
    expect(data.length).toBe(360);
    expect(data.find((d) => d[0] === "2026-11-17")).toEqual(["2026-11-17", 75, 4, 2]);
    expect(data.filter((d) => d[2] === 0).length).toBe(358);
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    expect((o.visualMap as any).pieces.map((x: any) => x.color)).toEqual(P.heat);
    expect(fmt(o, { value: ["2026-11-17", 75, 4, 2] })).toContain("1 h 15 min · 2 sessões");
    expect(fmt(o, { value: ["2026-11-16", 0, 0, 0] })).toContain("Sem prática");
  });

  it("weekly and per-score bars are a single brand series with tooltips", () => {
    const w = weeklyOption(overview, P);
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const ws = (w.series as any)[0];
    expect(ws.data).toEqual([20, 75]);
    expect(ws.itemStyle.color).toBe(P.brand);
    expect(fmt(w, [{ dataIndex: 1 }])).toContain("1 h 15 min");

    const s = perScoreOption(overview, new Map([["a", "Bella Ciao"]]), P);
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    expect((s.yAxis as any).data).toEqual(["Bella Ciao", "(música removida)"]);
    expect(fmt(s, { dataIndex: 0 })).toBe("Bella Ciao<br/>1 h 15 min · 2 sessões");
  });

  it("tempo curve: brand line, 2 px, with the written tempo as reference", () => {
    const o = tempoOption(score, P);
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const line = (o.series as any)[0];
    expect(line.lineStyle).toEqual({ color: P.brand, width: 2 });
    expect(line.data).toEqual([
      ["2026-11-10", 72],
      ["2026-11-17", 118],
    ]);
    expect(line.markLine.data).toEqual([{ yAxis: 120 }]);
    expect(line.markLine.label.formatter).toBe("Original ♩ = 120");
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const y = o.yAxis as any;
    expect(y.min).toBeLessThanOrEqual(72);
    expect(y.max).toBeGreaterThanOrEqual(120);
    expect(fmt(o, [{ dataIndex: 0 }])).toContain("70% das notas certas");
    expect(fmt(o, [{ dataIndex: 1 }])).not.toContain("notas certas");
    expect(tempoOption({ ...score, targetBpm: null }, P).series).toMatchObject([
      { markLine: undefined },
    ]);
  });

  it("passages: percentages per group of measures, weakest first in the hint", () => {
    const o = passagesOption(score, P);
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    expect((o.series as any)[0].data).toEqual([95, 60, 80]);
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    expect((o.xAxis as any).data).toEqual(["1–4", "5–8", "9–10"]);
    expect(fmt(o, { dataIndex: 1 })).toBe("c. 5–8<br/>12 de 20 notas certas (60%)");
    expect(weakest(score).map((p) => p.from)).toEqual([5, 9]);
  });
});
