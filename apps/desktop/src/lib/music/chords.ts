/**
 * Chord helpers for the UI: display transposition, chart timelines (chord → ticks) and
 * lead-sheet harmony extraction from Verovio's MEI + timemap.
 */
import type { RawTimemapEntry } from "../verovio/timemap";

const SHARPS = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const FLATS = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];
const PC: Record<string, number> = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };

function shiftNote(note: string, semis: number, flats: boolean): string {
  const m = /^([A-G])([#b]*)$/.exec(note);
  if (!m) return note;
  let pc = PC[m[1]!]!;
  for (const a of m[2]!) pc += a === "#" ? 1 : -1;
  const names = flats ? FLATS : SHARPS;
  return names[(((pc + semis) % 12) + 12) % 12]!;
}

/** Transposes a normalized chord symbol (`Eb°`, `D7/F#`, `Am7(b5)`) by semitones. */
export function transposeSymbol(symbol: string, semis: number): string {
  if (!semis) return symbol;
  const m = /^([A-G][#b]?)(.*?)(?:\/([A-G][#b]?))?$/.exec(symbol);
  if (!m) return symbol;
  const flats = semis < 0 || m[1]!.includes("b");
  const root = shiftNote(m[1]!, semis, flats);
  const bass = m[3] ? `/${shiftNote(m[3], semis, flats)}` : "";
  return `${root}${m[2]}${bass}`;
}

export interface ChordEvent {
  tick: number;
  ticks: number;
  symbol: string;
}

export interface ChartChordRef {
  section: number;
  line: number;
  chord: number;
}

/** Sequential chord timeline of a chart: each chord lasts `beats` meter units. */
export function chartTimeline(
  chords: { symbol: string; beats: number; ref: ChartChordRef }[],
  ppq: number,
  meter: [number, number],
): (ChordEvent & { ref: ChartChordRef })[] {
  const unit = (ppq * 4) / meter[1];
  let t = 0;
  return chords.map((c) => {
    const ticks = Math.max(1, Math.round(c.beats * unit));
    const ev = { tick: t, ticks, symbol: c.symbol, ref: c.ref };
    t += ticks;
    return ev;
  });
}

/** Index of the event sounding at `tick` (−1 before the first). */
export function eventAt(events: readonly ChordEvent[], tick: number): number {
  let lo = 0;
  let hi = events.length - 1;
  let ans = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (events[mid]!.tick <= tick + 1e-6) {
      ans = mid;
      lo = mid + 1;
    } else hi = mid - 1;
  }
  return ans;
}

/**
 * Chord symbols of a lead sheet, placed on the playback timeline. Uses `<harm tstamp>`
 * per measure (MEI) and the measure start times of Verovio's timemap, which already
 * expands repeats — so chords follow ritornellos and 1st/2nd endings.
 */
export function leadSheetHarmony(
  mei: string,
  timemap: RawTimemapEntry[],
  ppq: number,
): ChordEvent[] {
  const doc = new DOMParser().parseFromString(mei, "application/xml");
  const unitOf = new Map<string, number>();
  const harms = new Map<string, { beat: number; text: string }[]>();
  let unit = 4;
  for (const el of Array.from(doc.querySelectorAll("*"))) {
    const name = el.localName;
    if (name === "scoreDef" || name === "staffDef" || name === "meterSig") {
      const u =
        el.getAttribute("meter.unit") ?? (name === "meterSig" ? el.getAttribute("unit") : null);
      if (u) unit = Number(u) || unit;
    }
    if (name === "measure") {
      const id = el.getAttribute("xml:id");
      if (!id) continue;
      unitOf.set(id, unit);
      const list: { beat: number; text: string }[] = [];
      for (const h of Array.from(el.querySelectorAll("harm"))) {
        const text = (h.textContent ?? "").replace(/\s+/g, "").trim();
        const beat = Number(h.getAttribute("tstamp") ?? "1");
        if (text) list.push({ beat: Number.isFinite(beat) ? beat : 1, text });
      }
      list.sort((a, b) => a.beat - b.beat);
      harms.set(id, list);
    }
  }

  const measures = timemap.filter((e) => e.measureOn && typeof e.qstamp === "number");
  const lastQ = Math.max(0, ...timemap.map((e) => e.qstamp ?? 0));
  const events: ChordEvent[] = [];
  measures.forEach((m, i) => {
    const id = m.measureOn!;
    const start = m.qstamp!;
    const quartersPerBeat = 4 / (unitOf.get(id) ?? 4);
    for (const h of harms.get(id) ?? []) {
      events.push({
        tick: Math.round((start + (h.beat - 1) * quartersPerBeat) * ppq),
        ticks: 0,
        symbol: h.text,
      });
    }
    void i;
  });
  events.sort((a, b) => a.tick - b.tick);
  const end = Math.round(lastQ * ppq);
  events.forEach((e, i) => {
    const next = events[i + 1]?.tick ?? Math.max(end, e.tick + ppq);
    e.ticks = Math.max(1, next - e.tick);
  });
  return events;
}

export type HarmonicFunction = "tonic" | "subdominant" | "dominant";
export type Relation = "diatonic" | "secondary_dominant" | "borrowed";

/** CSS for a chord chip: translucent function color + outline style per relation. */
export function functionStyle(fn: HarmonicFunction | null, rel: Relation | null): string {
  if (!fn) return "--fn: var(--ink-2); border-style: solid;";
  const border = rel === "secondary_dominant" ? "dashed" : rel === "borrowed" ? "dotted" : "solid";
  return `--fn: var(--fn-${fn}); border-style: ${border};`;
}
