/**
 * Pure helpers over Verovio's timemap (no DOM). The timemap is already expanded for
 * repeats, so qstamps grow monotonically with playback, like MIDI ticks.
 */

export interface RawTimemapEntry {
  tstamp: number;
  qstamp?: number;
  on?: string[];
  off?: string[];
  measureOn?: string;
  tempo?: number;
}

export interface TimelineEntry {
  /** Position in quarter notes from the start. */
  q: number;
  /** Notes that start here. */
  on: string[];
  /** Every note sounding during [q, next q). */
  active: string[];
  /** Measure starting here, if any. */
  measure?: string;
}

export interface Timeline {
  entries: TimelineEntry[];
  /** For each note id, the first q at which it starts. */
  firstOnset: Map<string, number>;
  /** Measure ids in playback order with their start q. */
  measures: { id: string; q: number }[];
}

export function buildTimeline(raw: RawTimemapEntry[]): Timeline {
  const sorted = raw
    .filter((e) => typeof e.qstamp === "number")
    .sort((a, b) => (a.qstamp ?? 0) - (b.qstamp ?? 0));

  const sounding = new Set<string>();
  const entries: TimelineEntry[] = [];
  const firstOnset = new Map<string, number>();
  const measures: { id: string; q: number }[] = [];

  for (const e of sorted) {
    const q = e.qstamp ?? 0;
    for (const id of e.off ?? []) sounding.delete(id);
    for (const id of e.on ?? []) {
      sounding.add(id);
      if (!firstOnset.has(id)) firstOnset.set(id, q);
    }
    if (e.measureOn) measures.push({ id: e.measureOn, q });
    const last = entries.at(-1);
    if (last && Math.abs(last.q - q) < 1e-9) {
      // Merge entries at the same instant.
      last.on.push(...(e.on ?? []));
      last.active = [...sounding];
      last.measure ??= e.measureOn;
    } else {
      entries.push({ q, on: [...(e.on ?? [])], active: [...sounding], measure: e.measureOn });
    }
  }
  return { entries, firstOnset, measures };
}

/** Index of the last entry with q <= target (or -1 before the first). */
export function entryAt(entries: readonly TimelineEntry[], q: number): number {
  let lo = 0;
  let hi = entries.length - 1;
  let ans = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (entries[mid]!.q <= q + 1e-9) {
      ans = mid;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  return ans;
}

/** Index of the last entry at or before `q` that starts a note (cursor anchors on onsets). */
export function onsetAt(entries: readonly TimelineEntry[], q: number): number {
  let i = entryAt(entries, q);
  while (i >= 0 && entries[i]!.on.length === 0) i--;
  return i;
}

/** Next onset strictly after index `i`. */
export function nextOnset(entries: readonly TimelineEntry[], i: number): number {
  for (let j = i + 1; j < entries.length; j++) if (entries[j]!.on.length) return j;
  return -1;
}

/** Start q of the measure containing `q`, and of the next measure. */
export function measureBounds(t: Timeline, q: number): { start: number; end: number } | null {
  const ms = t.measures;
  if (!ms.length) return null;
  let i = ms.length - 1;
  while (i > 0 && ms[i]!.q > q + 1e-9) i--;
  const end = ms[i + 1]?.q ?? t.entries.at(-1)?.q ?? ms[i]!.q;
  return { start: ms[i]!.q, end };
}
