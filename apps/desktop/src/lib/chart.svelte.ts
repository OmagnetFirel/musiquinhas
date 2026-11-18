/**
 * Chord chart screen state: the chart document, harmonic analysis, the chord timeline the
 * accompaniment follows, and edits (auto-saved).
 */
import { api, type ChordAnalysis, type ChordChart, type PlacedChord } from "./ipc";
import { chartTimeline, eventAt, type ChartChordRef, type ChordEvent } from "./music/chords";
import { player } from "./player.svelte";

export const CHART_PPQ = 480;

export const PATTERNS = [
  { id: "block", label: "Bloco" },
  { id: "arpeggio", label: "Arpejo" },
  { id: "strum", label: "Batida de violão" },
  { id: "baiao", label: "Baião" },
] as const;

export const METERS: [number, number][] = [
  [2, 4],
  [3, 4],
  [4, 4],
  [6, 8],
  [12, 8],
];

type TimedChord = ChordEvent & { ref: ChartChordRef };

class ChartStore {
  chart = $state<ChordChart | null>(null);
  analysis = $state<ChordAnalysis[]>([]);
  selected = $state<ChartChordRef | null>(null);
  error = $state<string | null>(null);
  saving = $state(false);
  originals = $state<string[]>([]);
  showOriginal = $state(false);

  private saveTimer: ReturnType<typeof setTimeout> | undefined;
  private reloadTimer: ReturnType<typeof setTimeout> | undefined;

  /** Chords in playing order with their place in the document. */
  get flat(): { symbol: string; beats: number; ref: ChartChordRef; chord: PlacedChord }[] {
    const out: { symbol: string; beats: number; ref: ChartChordRef; chord: PlacedChord }[] = [];
    this.chart?.sections.forEach((s, si) =>
      s.lines.forEach((l, li) =>
        l.chords.forEach((c, ci) =>
          out.push({
            symbol: c.symbol,
            beats: c.beats,
            ref: { section: si, line: li, chord: ci },
            chord: c,
          }),
        ),
      ),
    );
    return out;
  }

  get timeline(): TimedChord[] {
    const c = this.chart;
    if (!c) return [];
    return chartTimeline(
      this.flat.filter((f) => !f.chord.unknown),
      CHART_PPQ,
      c.time_signature,
    );
  }

  /** Index into `flat` of the chord sounding now (−1 when not playing this chart). */
  currentFlatIndex(tick: number): number {
    if (player.mode !== "chart" || !this.chart || player.chartId !== this.chart.meta.id) return -1;
    const tl = this.timeline;
    const i = eventAt(tl, tick);
    if (i < 0) return -1;
    const ref = tl[i]!.ref;
    return this.flat.findIndex(
      (f) => f.ref.section === ref.section && f.ref.line === ref.line && f.ref.chord === ref.chord,
    );
  }

  async open(id: string): Promise<void> {
    this.error = null;
    this.selected = null;
    this.originals = [];
    try {
      this.chart = await api.chartGet(id);
      await this.analyse();
      void this.loadOriginals();
    } catch (e) {
      this.error = String(e);
    }
  }

  private async loadOriginals(): Promise<void> {
    const c = this.chart;
    if (!c?.origin) return;
    const urls: string[] = [];
    for (let p = 0; p < Math.min(c.origin.page_count, 4); p++) {
      urls.push(await api.chartOriginalImage(c.meta.id, p, 900));
      this.originals = [...urls];
    }
  }

  async analyse(): Promise<void> {
    const c = this.chart;
    if (!c) return;
    const r = await api.harmonyAnalyse(
      this.flat.map((f) => f.symbol),
      c.key,
    );
    this.analysis = r.items;
    if (!c.key && r.key) c.key = r.key;
  }

  /** Loads the accompaniment into the engine (and the player bar). */
  async load(): Promise<void> {
    const c = this.chart;
    if (!c) return;
    const events = this.timeline.map(({ tick, ticks, symbol }) => ({ tick, ticks, symbol }));
    const info = await api.chartPlay(
      { events, pattern: c.pattern, program: c.program },
      c.bpm,
      c.time_signature,
    );
    player.setChartSong(info, c.title, c.meta.id);
  }

  async play(): Promise<void> {
    if (player.mode !== "chart" || player.chartId !== this.chart?.meta.id || !player.song)
      await this.load();
    await player.togglePlay();
  }

  private changed(soundChanged = true): void {
    if (!this.chart) return;
    clearTimeout(this.saveTimer);
    this.saveTimer = setTimeout(() => void this.save(false), 600);
    if (soundChanged && player.mode === "chart" && player.chartId === this.chart.meta.id) {
      clearTimeout(this.reloadTimer);
      this.reloadTimer = setTimeout(() => void this.reload(), 300);
    }
  }

  /** Re-generates the accompaniment, keeping the position and play state. */
  private async reload(): Promise<void> {
    const wasPlaying = player.playing;
    const tick = player.tick;
    await this.load();
    await api.seek(Math.min(tick, player.durationTicks));
    if (wasPlaying) await api.play();
  }

  async save(reviewed: boolean): Promise<void> {
    const c = this.chart;
    if (!c) return;
    this.saving = true;
    try {
      if (reviewed) c.review_status = "reviewed";
      const saved = await api.chartSave($state.snapshot(c) as ChordChart);
      // Keep local edits made while saving; adopt normalized symbols and timestamps.
      c.meta = saved.meta;
      saved.sections.forEach((s, si) =>
        s.lines.forEach((l, li) =>
          l.chords.forEach((ch, ci) => {
            const local = c.sections[si]?.lines[li]?.chords[ci];
            if (local && local.symbol.trim() === ch.symbol.trim()) local.unknown = ch.unknown;
            else if (local) {
              local.symbol = ch.symbol;
              local.unknown = ch.unknown;
            }
          }),
        ),
      );
    } catch (e) {
      this.error = String(e);
    } finally {
      this.saving = false;
    }
  }

  chordAt(ref: ChartChordRef): PlacedChord | null {
    return this.chart?.sections[ref.section]?.lines[ref.line]?.chords[ref.chord] ?? null;
  }

  setSymbol(ref: ChartChordRef, symbol: string): void {
    const c = this.chordAt(ref);
    if (!c) return;
    c.symbol = symbol.trim();
    c.unknown = false;
    this.changed();
    void this.analyse();
  }

  setBeats(ref: ChartChordRef, beats: number): void {
    const c = this.chordAt(ref);
    if (!c) return;
    c.beats = Math.min(64, Math.max(0.5, Math.round(beats * 2) / 2));
    this.changed();
  }

  setAllBeats(beats: number): void {
    for (const f of this.flat) f.chord.beats = beats;
    this.changed();
  }

  removeChord(ref: ChartChordRef): void {
    const line = this.chart?.sections[ref.section]?.lines[ref.line];
    if (!line) return;
    line.chords.splice(ref.chord, 1);
    this.selected = null;
    this.changed();
    void this.analyse();
  }

  insertAfter(ref: ChartChordRef): void {
    const line = this.chart?.sections[ref.section]?.lines[ref.line];
    const src = line?.chords[ref.chord];
    if (!line || !src) return;
    line.chords.splice(ref.chord + 1, 0, {
      symbol: src.symbol,
      char_offset: src.char_offset + Math.max(2, src.symbol.length + 1),
      beats: src.beats,
      unknown: false,
    });
    this.selected = { ...ref, chord: ref.chord + 1 };
    this.changed();
    void this.analyse();
  }

  setLyrics(section: number, line: number, text: string): void {
    const l = this.chart?.sections[section]?.lines[line];
    if (!l) return;
    l.lyrics = text;
    this.changed(false);
  }

  setMeta(
    patch: Partial<
      Pick<
        ChordChart,
        "title" | "composer" | "bpm" | "time_signature" | "pattern" | "program" | "key"
      >
    >,
  ): void {
    if (!this.chart) return;
    Object.assign(this.chart, patch);
    this.changed("title" in patch || "composer" in patch ? false : true);
    if ("key" in patch) void this.analyse();
  }
}

export const chartStore = new ChartStore();
