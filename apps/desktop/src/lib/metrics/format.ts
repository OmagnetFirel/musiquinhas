/** PT-BR formatting for the metrics screen. */
import type { IsoDate } from "../ipc";
import { t } from "../i18n";

/** "YYYY-MM-DD" as a local date (no UTC shift). */
export function parseDate(d: IsoDate): Date {
  const [y, m, day] = d.split("-").map(Number);
  return new Date(y ?? 1970, (m ?? 1) - 1, day ?? 1);
}

export function isoDate(d: Date): IsoDate {
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

/** Every day from `from` to `to`, inclusive. */
export function eachDay(from: IsoDate, to: IsoDate): IsoDate[] {
  const out: IsoDate[] = [];
  const d = parseDate(from);
  const end = parseDate(to).getTime();
  while (d.getTime() <= end) {
    out.push(isoDate(d));
    d.setDate(d.getDate() + 1);
  }
  return out;
}

/** 45 → "45 min", 135 → "2 h 15 min", 120 → "2 h". */
export function fmtMinutes(min: number): string {
  const m = Math.round(min);
  if (m < 60) return `${m} min`;
  const h = Math.floor(m / 60);
  const r = m % 60;
  return r ? `${h} h ${r} min` : `${h} h`;
}

const dayFmt = new Intl.DateTimeFormat("pt-BR", { day: "numeric", month: "short" });
const fullFmt = new Intl.DateTimeFormat("pt-BR", {
  weekday: "short",
  day: "numeric",
  month: "short",
  year: "numeric",
});
const longFmt = new Intl.DateTimeFormat("pt-BR", {
  day: "numeric",
  month: "long",
  year: "numeric",
});

/** "3 de nov." */
export const fmtDay = (d: IsoDate): string => dayFmt.format(parseDate(d));
/** "ter., 17 de nov. de 2026" */
export const fmtFullDay = (d: IsoDate): string => fullFmt.format(parseDate(d));
/** "17 de novembro de 2026" */
export const fmtLongDay = (d: IsoDate): string => longFmt.format(parseDate(d));

export const fmtPct = (x: number): string => `${Math.round(x * 100)}%`;

/** Short month names for the heatmap axis. */
export const MONTHS = [
  "jan",
  "fev",
  "mar",
  "abr",
  "mai",
  "jun",
  "jul",
  "ago",
  "set",
  "out",
  "nov",
  "dez",
];

/** "1 sessão", "3 sessões". */
export const fmtSessions = (n: number): string =>
  n === 1 ? t("metrics.sessionOne") : t("metrics.sessionMany", { n });
