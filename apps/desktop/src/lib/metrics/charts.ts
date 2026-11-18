/**
 * ECharts options for the metrics screen. Pure functions of the data and a palette read
 * from the design tokens, so they are testable without a DOM and every color follows the
 * theme (no raw hex anywhere). Rules (docs/adr/0015): one series per chart in `--brand`,
 * lines 2 px, grid and axes in `--border` / `--ink-muted`, tooltip on every chart and a
 * table alternative next to it (rendered by the screen). ECharts' own aria text is left off:
 * it is English-only; the chart's PT-BR label and the table carry the information.
 */
import type { EChartsOption } from "echarts";
import type { MetricsOverview, ScoreMetrics } from "../ipc";
import { t } from "../i18n";
import {
  MONTHS,
  eachDay,
  fmtDay,
  fmtFullDay,
  fmtMinutes,
  fmtPct,
  fmtSessions,
  isoDate,
} from "./format";

export interface Palette {
  brand: string;
  ink: string;
  ink2: string;
  inkMuted: string;
  border: string;
  cardBg: string;
  tooltipBg: string;
  tooltipFg: string;
  /** Heatmap levels 0 (no practice) ..= 4. */
  heat: [string, string, string, string, string];
  font: string;
  reducedMotion: boolean;
}

const TOKENS = {
  brand: "--brand",
  ink: "--ink",
  ink2: "--ink-2",
  inkMuted: "--ink-muted",
  border: "--border",
  cardBg: "--card-bg",
  tooltipBg: "--tooltip-bg",
  tooltipFg: "--tooltip-fg",
} as const;

/** Resolves the tokens of the current theme. */
export function readPalette(el: Element = document.documentElement): Palette {
  const css = getComputedStyle(el);
  const v = (name: string) => css.getPropertyValue(name).trim();
  const out = Object.fromEntries(Object.entries(TOKENS).map(([k, name]) => [k, v(name)])) as Record<
    keyof typeof TOKENS,
    string
  >;
  return {
    ...out,
    heat: [v("--heat-0"), v("--heat-1"), v("--heat-2"), v("--heat-3"), v("--heat-4")],
    font: getComputedStyle(document.body).fontFamily || "sans-serif",
    reducedMotion: window.matchMedia("(prefers-reduced-motion: reduce)").matches,
  };
}

function base(p: Palette): EChartsOption {
  return {
    backgroundColor: "transparent",
    textStyle: { fontFamily: p.font, color: p.ink2 },
    animation: !p.reducedMotion,
    animationDuration: 250,
    animationEasing: "cubicOut",
    tooltip: {
      backgroundColor: p.tooltipBg,
      borderColor: p.tooltipBg,
      textStyle: { color: p.tooltipFg, fontFamily: p.font, fontSize: 12 },
      confine: true,
    },
  };
}

const axisCommon = (p: Palette) => ({
  axisLine: { lineStyle: { color: p.border } },
  axisTick: { show: false },
  axisLabel: { color: p.inkMuted, fontSize: 11 },
  splitLine: { lineStyle: { color: p.border } },
});

/** GitHub-style year of practice: one cell per day, four violet levels plus "none". */
export function heatmapOption(o: MetricsOverview, p: Palette): EChartsOption {
  const byDay = new Map(o.days.map((d) => [d.date, d]));
  const data = eachDay(o.from, o.today).map((date) => {
    const d = byDay.get(date);
    return [date, d?.minutes ?? 0, d?.level ?? 0, d?.sessions ?? 0];
  });
  return {
    ...base(p),
    tooltip: {
      ...(base(p).tooltip as object),
      formatter: (params: unknown) => {
        const [date, minutes, , sessions] = (params as { value: [string, number, number, number] })
          .value;
        const what = minutes
          ? t("metrics.dayPracticed", {
              time: fmtMinutes(minutes),
              sessions: fmtSessions(sessions),
            })
          : t("metrics.dayNone");
        return `${fmtFullDay(date)}<br/>${what}`;
      },
    },
    visualMap: {
      show: false,
      type: "piecewise",
      dimension: 2,
      pieces: p.heat.map((color, value) => ({ value, color })),
    },
    calendar: {
      range: [o.from, o.today],
      top: 22,
      left: 34,
      right: 4,
      bottom: 2,
      cellSize: ["auto", 14],
      splitLine: { show: false },
      itemStyle: { color: p.heat[0], borderColor: p.cardBg, borderWidth: 3 },
      yearLabel: { show: false },
      // Sunday first; only Mon/Wed/Fri are labelled, like GitHub.
      dayLabel: {
        firstDay: 1,
        nameMap: ["", "seg", "", "qua", "", "sex", ""],
        color: p.inkMuted,
        fontSize: 11,
      },
      monthLabel: { nameMap: MONTHS, color: p.inkMuted, fontSize: 11 },
    },
    series: [{ type: "heatmap", coordinateSystem: "calendar", data }],
  };
}

/** Minutes practiced per week (last weeks, including empty ones). */
export function weeklyOption(o: MetricsOverview, p: Palette): EChartsOption {
  return {
    ...base(p),
    grid: { top: 12, left: 8, right: 8, bottom: 4, containLabel: true },
    tooltip: {
      ...(base(p).tooltip as object),
      trigger: "axis",
      axisPointer: { type: "shadow" },
      formatter: (params: unknown) => {
        const [x] = params as { dataIndex: number }[];
        const w = o.weeks[x?.dataIndex ?? 0];
        return w
          ? `${t("metrics.weekOf", { day: fmtDay(w.start) })}<br/>${fmtMinutes(w.minutes)}`
          : "";
      },
    },
    xAxis: {
      type: "category",
      data: o.weeks.map((w) => fmtDay(w.start)),
      ...axisCommon(p),
      axisLabel: { color: p.inkMuted, fontSize: 11, interval: 3 },
      splitLine: { show: false },
    },
    yAxis: {
      type: "value",
      minInterval: 60,
      ...axisCommon(p),
      axisLine: { show: false },
      axisLabel: {
        color: p.inkMuted,
        fontSize: 11,
        formatter: (v: number) => (v ? `${Math.round(v / 60)} h` : "0"),
      },
    },
    series: [
      {
        type: "bar",
        name: t("metrics.weekly"),
        data: o.weeks.map((w) => w.minutes),
        itemStyle: { color: p.brand, borderRadius: [3, 3, 0, 0] },
        barMaxWidth: 18,
      },
    ],
  };
}

/** Minutes per piece, most practiced on top, with direct labels. */
export function perScoreOption(
  o: MetricsOverview,
  titles: Map<string, string>,
  p: Palette,
  limit = 8,
): EChartsOption {
  const rows = o.scores.slice(0, limit);
  const name = (id: string) => titles.get(id) ?? t("metrics.removedScore");
  return {
    ...base(p),
    grid: { top: 4, left: 8, right: 72, bottom: 4, containLabel: true },
    tooltip: {
      ...(base(p).tooltip as object),
      trigger: "item",
      formatter: (params: unknown) => {
        const r = rows[(params as { dataIndex: number }).dataIndex];
        return r
          ? `${name(r.scoreId)}<br/>${fmtMinutes(r.minutes)} · ${fmtSessions(r.sessions)}`
          : "";
      },
    },
    xAxis: { type: "value", show: false },
    yAxis: {
      type: "category",
      inverse: true,
      data: rows.map((r) => name(r.scoreId)),
      ...axisCommon(p),
      axisLine: { show: false },
      axisLabel: { color: p.ink2, fontSize: 12, width: 160, overflow: "truncate" },
    },
    series: [
      {
        type: "bar",
        data: rows.map((r) => r.minutes),
        itemStyle: { color: p.brand, borderRadius: [0, 3, 3, 0] },
        barMaxWidth: 16,
        label: {
          show: true,
          position: "right",
          color: p.ink2,
          fontSize: 12,
          formatter: (v: { value: unknown }) => fmtMinutes(Number(v.value)),
        },
      },
    ],
  };
}

/** Fastest tempo per day, with the written tempo as a dashed reference line. */
export function tempoOption(m: ScoreMetrics, p: Palette): EChartsOption {
  const bpms = m.tempo.map((x) => x.bpm);
  const low = Math.min(...bpms, m.targetBpm ?? Infinity);
  const high = Math.max(...bpms, m.targetBpm ?? 0);
  return {
    ...base(p),
    grid: { top: 24, left: 8, right: 16, bottom: 4, containLabel: true },
    tooltip: {
      ...(base(p).tooltip as object),
      trigger: "axis",
      formatter: (params: unknown) => {
        const [x] = params as { dataIndex: number }[];
        const pt = m.tempo[x?.dataIndex ?? 0];
        if (!pt) return "";
        const acc =
          pt.accuracy === null
            ? ""
            : `<br/>${t("metrics.rightNotes", { pct: fmtPct(pt.accuracy) })}`;
        return `${fmtFullDay(pt.date)}<br/>♩ = ${pt.bpm}${acc}`;
      },
    },
    xAxis: {
      type: "time",
      ...axisCommon(p),
      splitLine: { show: false },
      axisLabel: {
        color: p.inkMuted,
        fontSize: 11,
        formatter: (v: number) => fmtDay(isoDate(new Date(v))),
        hideOverlap: true,
      },
    },
    yAxis: {
      type: "value",
      name: "BPM",
      nameTextStyle: { color: p.inkMuted, fontSize: 11, align: "left" },
      min: Math.max(0, Math.floor((low * 0.9) / 10) * 10),
      max: Math.ceil((high * 1.05) / 10) * 10,
      ...axisCommon(p),
      axisLine: { show: false },
    },
    series: [
      {
        type: "line",
        name: t("metrics.tempo"),
        data: m.tempo.map((x) => [x.date, x.bpm]),
        lineStyle: { color: p.brand, width: 2 },
        itemStyle: { color: p.brand },
        symbol: "circle",
        symbolSize: 5,
        showSymbol: m.tempo.length <= 40,
        markLine:
          m.targetBpm === null
            ? undefined
            : {
                silent: true,
                symbol: "none",
                lineStyle: { color: p.inkMuted, type: "dashed", width: 1 },
                label: {
                  position: "insideStartTop",
                  color: p.ink2,
                  fontSize: 11,
                  formatter: t("metrics.original", { bpm: m.targetBpm }),
                },
                data: [{ yAxis: m.targetBpm }],
              },
      },
    ],
  };
}

/** Accuracy per passage of four measures, with direct percentage labels. */
export function passagesOption(m: ScoreMetrics, p: Palette): EChartsOption {
  return {
    ...base(p),
    grid: { top: 20, left: 8, right: 8, bottom: 4, containLabel: true },
    tooltip: {
      ...(base(p).tooltip as object),
      trigger: "item",
      formatter: (params: unknown) => {
        const x = m.passages[(params as { dataIndex: number }).dataIndex];
        return x
          ? `${passageLabel(x.from, x.to)}<br/>${t("metrics.passageTip", {
              right: x.right,
              judged: x.judged,
              pct: fmtPct(x.accuracy),
            })}`
          : "";
      },
    },
    xAxis: {
      type: "category",
      data: m.passages.map((x) => passageLabel(x.from, x.to, true)),
      ...axisCommon(p),
      splitLine: { show: false },
      axisLabel: { color: p.inkMuted, fontSize: 11, hideOverlap: true },
    },
    yAxis: {
      type: "value",
      min: 0,
      max: 100,
      interval: 25,
      ...axisCommon(p),
      axisLine: { show: false },
      axisLabel: { color: p.inkMuted, fontSize: 11, formatter: "{value}%" },
    },
    series: [
      {
        type: "bar",
        data: m.passages.map((x) => Math.round(x.accuracy * 100)),
        itemStyle: { color: p.brand, borderRadius: [3, 3, 0, 0] },
        barMaxWidth: 28,
        label: {
          show: m.passages.length <= 24,
          position: "top",
          color: p.ink2,
          fontSize: 11,
          formatter: "{c}%",
        },
      },
    ],
  };
}

/** "c. 5–8" (or "5–8" on a crowded axis). */
export function passageLabel(from: number, to: number, short = false): string {
  const range = from === to ? `${from}` : `${from}–${to}`;
  return short ? range : t("metrics.measures", { range });
}

/** The weakest passages (below 85%), worst first. */
export function weakest(m: ScoreMetrics, n = 3): ScoreMetrics["passages"] {
  return [...m.passages]
    .filter((x) => x.accuracy < 0.85)
    .sort((a, b) => a.accuracy - b.accuracy)
    .slice(0, n);
}
