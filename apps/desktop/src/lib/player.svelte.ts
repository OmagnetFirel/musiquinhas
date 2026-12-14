/**
 * Player state shared by the Player screen and the global player bar.
 * The audio engine (Rust) is the source of truth for position; this store mirrors it and
 * extrapolates between 60 Hz updates for a smooth cursor.
 */
import {
  api,
  hasBackend,
  onAudio,
  onEnded,
  onPosition,
  type ScoreDetail,
  type SongInfo,
} from "./ipc";
import { leadSheetHarmony, type ChordEvent } from "./music/chords";
import { renderScore, toMei, type RenderResult } from "./verovio/client";
import type { RenderTimings } from "./verovio/protocol";
import {
  buildTimeline,
  measureBounds,
  type RawTimemapEntry,
  type Timeline,
} from "./verovio/timemap";

export interface Part {
  name: string;
  tracks: number[];
  program: number;
  muted: boolean;
  solo: boolean;
}

export const SPEED_MIN = 0.25;
export const SPEED_MAX = 2;
export const TRANSPOSE_RANGE = 12;

class PlayerStore {
  score = $state<ScoreDetail | null>(null);
  song = $state<SongInfo | null>(null);
  pages = $state<string[]>([]);
  timeline = $state<Timeline | null>(null);
  rendering = $state(false);
  error = $state<string | null>(null);
  timings = $state<RenderTimings | null>(null);

  tick = $state(0);
  playing = $state(false);
  countingIn = $state(false);
  bpm = $state(120);
  /** performance.now() of the last position update (for extrapolation). */
  updatedAt = 0;

  speed = $state(1);
  transpose = $state(0);
  metronome = $state(false);
  countIn = $state(false);
  loopA = $state<number | null>(null);
  loopB = $state<number | null>(null);
  parts = $state<Part[]>([]);

  audioReady = $state(false);
  audioError = $state<string | null>(null);

  /** What is loaded in the engine: a score (with engraving) or a chord chart. */
  mode = $state<"score" | "chart">("score");
  chartTitle = $state<string | null>(null);
  chartId = $state<string | null>(null);

  /** Chord symbols written in the score (lead sheets). */
  harmony = $state<ChordEvent[]>([]);
  /** Chords in use: the score's, or generated/reharmonized ones (docs/adr/0024). */
  chords = $state<ChordEvent[]>([]);
  accompaniment = $state(false);
  accompPattern = $state("block");
  accompProgram = $state(0);
  /** Raw Verovio timemap of the current render (repeats expanded). */
  timemap: RawTimemapEntry[] = [];

  private pageWidth = 0;
  private listening = false;

  get title(): string | null {
    return this.mode === "chart" ? this.chartTitle : (this.score?.title ?? null);
  }

  get ppq(): number {
    return this.song?.ppq ?? 120;
  }

  get durationTicks(): number {
    return this.song?.endTick ?? 0;
  }

  /** Effective tempo at the original score tempo, for the "BPM" readout. */
  get baseBpm(): number {
    return this.speed > 0 ? this.bpm / this.speed : this.bpm;
  }

  async init(): Promise<void> {
    if (this.listening || !hasBackend()) return;
    this.listening = true;
    await onPosition((p) => {
      this.tick = p.tick;
      this.playing = p.playing;
      this.countingIn = p.countingIn;
      this.bpm = p.bpm;
      this.updatedAt = performance.now();
    });
    await onEnded(() => {
      this.playing = false;
    });
    await onAudio((ok, message) => {
      this.audioReady = ok;
      this.audioError = ok ? null : (message ?? "Erro de áudio");
    });
    const status = await api.audioStatus();
    this.audioReady = status.synthReady;
    this.audioError = status.available ? status.error : status.error;
  }

  /** Position estimate for animation frames (ticks). */
  estimateTick(now: number): number {
    if (!this.playing || this.countingIn) return this.tick;
    const dt = Math.min(now - this.updatedAt, 100);
    return this.tick + (dt * this.bpm * this.ppq) / 60000;
  }

  async open(id: string, force = false): Promise<void> {
    if (this.score?.id === id && !force) return;
    if (this.playing) await api.pause();
    this.mode = "score";
    this.score = await api.getScore(id);
    this.song = null;
    this.parts = [];
    this.harmony = [];
    this.chords = [];
    this.accompaniment = false;
    this.pages = [];
    this.timeline = null;
    this.tick = 0;
    this.transpose = 0;
    this.speed = 1;
    this.loopA = this.loopB = null;
    await Promise.all([api.setSpeed(1), api.setTranspose(0)]);
    if (this.pageWidth) await this.render(this.pageWidth, true);
  }

  /** (Re)renders the engraving for a given page width. Loads MIDI when `withMidi`. */
  async render(pageWidth: number, withMidi = false): Promise<void> {
    this.pageWidth = pageWidth;
    const score = this.score;
    if (!score) return;
    const needMidi = withMidi || !this.song;
    this.rendering = true;
    this.error = null;
    let result: RenderResult;
    try {
      result = await renderScore(
        {
          data: score.mei ?? score.musicxml,
          pageWidth,
          scale: 40,
          // The MIDI must come from the untransposed score (the engine transposes audio).
          transpose: needMidi ? 0 : this.transpose,
          withMidi: needMidi,
        },
        {
          onLayout: (n) => (this.pages = new Array<string>(n).fill("")),
          onPage: (p, svg) => {
            this.pages[p - 1] = svg;
          },
        },
      );
    } catch (e) {
      if (e instanceof DOMException && e.name === "AbortError") return;
      this.error = e instanceof Error ? e.message : String(e);
      this.rendering = false;
      return;
    }
    this.timeline = buildTimeline(result.timemap);
    this.timemap = result.timemap;
    this.timings = result.timings;
    this.rendering = false;
    if (needMidi && result.midi) {
      const song = await api.load(result.midi);
      this.song = song;
      this.parts = groupParts(song);
      if (this.metronome) await api.setMetronome(true);
      if (this.countIn) await api.setCountIn(true);
      void this.loadHarmony(score);
      // Re-apply a transposition chosen while the MIDI render was in flight.
      if (this.transpose) {
        await api.setTranspose(this.transpose);
        await this.render(pageWidth);
      }
    }
  }

  /** Finds chord symbols in the score (lead sheets) for the accompaniment option. */
  private async loadHarmony(score: ScoreDetail): Promise<void> {
    const xml = score.mei ?? score.musicxml;
    if (!/<harmony[s>]|<harm[s>]/.test(xml)) {
      this.harmony = [];
      return;
    }
    try {
      const mei = score.mei ?? (await toMei(score.musicxml));
      this.harmony = leadSheetHarmony(mei, this.timemap, this.ppq);
    } catch {
      this.harmony = [];
    }
    if (!this.chords.length) this.chords = this.harmony;
  }

  /** Switches the chords in use; the accompaniment follows if it is on. */
  async useChords(events: ChordEvent[]): Promise<void> {
    this.chords = events;
    if (this.accompaniment || !events.length) await this.setAccompaniment(this.accompaniment);
  }

  /** Turns the generated accompaniment on/off or applies new pattern/instrument. */
  async setAccompaniment(on: boolean, pattern?: string, program?: number): Promise<void> {
    if (pattern !== undefined) this.accompPattern = pattern;
    if (program !== undefined) this.accompProgram = program;
    const wasOn = this.accompaniment;
    this.accompaniment = on && this.chords.length > 0;
    if (!wasOn && !this.accompaniment) return;
    const events = this.chords.map(({ tick, ticks, symbol }) => ({ tick, ticks, symbol }));
    const song = await api.accompany(
      this.accompaniment
        ? { events, pattern: this.accompPattern, program: this.accompProgram }
        : null,
    );
    this.song = song;
    this.parts = groupParts(song);
  }

  /** Loads a song that has no engraving (chord charts). */
  setChartSong(info: SongInfo, title: string, id: string): void {
    this.mode = "chart";
    this.chartTitle = title;
    this.chartId = id;
    this.song = info;
    this.parts = groupParts(info);
    this.tick = 0;
    this.loopA = this.loopB = null;
  }

  async togglePlay(): Promise<void> {
    if (!this.song) return;
    if (this.playing) await api.pause();
    else await api.play();
  }

  async stop(): Promise<void> {
    await api.stop();
  }

  async seek(tick: number): Promise<void> {
    const t = Math.max(0, Math.min(tick, this.durationTicks));
    this.tick = t;
    this.updatedAt = performance.now();
    await api.seek(t);
  }

  async seekQ(q: number): Promise<void> {
    await this.seek(q * this.ppq);
  }

  async setSpeed(speed: number): Promise<void> {
    this.speed = Math.min(SPEED_MAX, Math.max(SPEED_MIN, speed));
    await api.setSpeed(this.speed);
  }

  async setTranspose(semitones: number): Promise<void> {
    const t = Math.max(-TRANSPOSE_RANGE, Math.min(TRANSPOSE_RANGE, Math.round(semitones)));
    if (t === this.transpose) return;
    this.transpose = t;
    await api.setTranspose(t);
    if (this.pageWidth && this.song && this.mode === "score") await this.render(this.pageWidth);
  }

  async setProgram(partIndex: number, program: number): Promise<void> {
    const part = this.parts[partIndex];
    if (!part) return;
    part.program = program;
    await Promise.all(part.tracks.map((t) => api.setProgram(t, program)));
  }

  async toggleMute(partIndex: number): Promise<void> {
    const part = this.parts[partIndex];
    if (!part) return;
    part.muted = !part.muted;
    await Promise.all(part.tracks.map((t) => api.setMute(t, part.muted)));
  }

  /** Sends every part's mute state to the engine again. */
  async applyMutes(): Promise<void> {
    if (!hasBackend()) return;
    await Promise.all(
      this.parts.flatMap((p) => p.tracks.map((t) => api.setMute(t, p.muted))),
    ).catch(() => undefined);
  }

  async toggleSolo(partIndex: number): Promise<void> {
    const part = this.parts[partIndex];
    if (!part) return;
    part.solo = !part.solo;
    await Promise.all(part.tracks.map((t) => api.setSolo(t, part.solo)));
  }

  async toggleMetronome(): Promise<void> {
    this.metronome = !this.metronome;
    await api.setMetronome(this.metronome);
  }

  async toggleCountIn(): Promise<void> {
    this.countIn = !this.countIn;
    await api.setCountIn(this.countIn);
  }

  /** Sets A or B at the current measure boundary. */
  async markLoop(which: "a" | "b"): Promise<void> {
    if (!this.timeline) return;
    const q = this.tick / this.ppq;
    const bounds = measureBounds(this.timeline, q);
    const start = Math.round((bounds?.start ?? q) * this.ppq);
    const end = Math.round((bounds?.end ?? q) * this.ppq);
    if (which === "a") {
      this.loopA = start;
      if (this.loopB !== null && this.loopB <= start) this.loopB = null;
    } else {
      this.loopB = Math.max(end, (this.loopA ?? 0) + 1);
      this.loopA ??= 0;
    }
    await this.applyLoop();
  }

  async clearLoop(): Promise<void> {
    this.loopA = this.loopB = null;
    await this.applyLoop();
  }

  private async applyLoop(): Promise<void> {
    const on = this.loopA !== null && this.loopB !== null;
    await api.setLoop(on ? this.loopA : null, on ? this.loopB : null);
  }
}

/** Groups engine tracks by part name (a piano part has one track per staff). */
export function groupParts(song: SongInfo): Part[] {
  const parts: Part[] = [];
  for (const t of song.tracks) {
    const existing = parts.find((p) => p.name === t.name);
    if (existing) existing.tracks.push(t.index);
    else
      parts.push({
        name: t.name,
        tracks: [t.index],
        program: t.program,
        muted: false,
        solo: false,
      });
  }
  return parts;
}

export function formatTime(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

export const player = new PlayerStore();
