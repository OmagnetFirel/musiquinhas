/**
 * Chords panel state: where the chords come from (the score, created from the melody or
 * reharmonized), the generated suggestions with their explanations, and how to play each
 * chord on the chosen instrument (docs/adr/0024). The algorithms run in Rust.
 */
import {
  api,
  hasBackend,
  type ChordDiagram,
  type HarmonyDensity,
  type HarmonyEvent,
  type HarmonyStyle,
  type HarmonyWhy,
  type LeftHand,
} from "./ipc";
import { player } from "./player.svelte";
import { transposeSymbol, type ChordEvent } from "./music/chords";

export type HarmonySource = "score" | "create" | "reharm";

/** A chord in use; generated chords explain themselves. */
export type ShownChord = ChordEvent & { why?: HarmonyWhy };

export const KEYS = [
  "C",
  "G",
  "D",
  "A",
  "E",
  "B",
  "F#",
  "Db",
  "Ab",
  "Eb",
  "Bb",
  "F",
  "Am",
  "Em",
  "Bm",
  "F#m",
  "C#m",
  "G#m",
  "Ebm",
  "Bbm",
  "Fm",
  "Cm",
  "Gm",
  "Dm",
];

const PREFS = "musiquinhas.harmony";

interface Prefs {
  style: HarmonyStyle;
  density: HarmonyDensity;
  leftHand: LeftHand;
}

function loadPrefs(): Partial<Prefs> {
  try {
    return JSON.parse(localStorage.getItem(PREFS) ?? "{}") as Partial<Prefs>;
  } catch {
    return {};
  }
}

class HarmonyStore {
  source = $state<HarmonySource>("score");
  style = $state<HarmonyStyle>(loadPrefs().style ?? "popular");
  density = $state<HarmonyDensity>(loadPrefs().density ?? "bar");
  /** "auto" or a key name. */
  key = $state("auto");
  suggestions = $state<HarmonyEvent[][]>([]);
  selected = $state(0);
  keys = $state<{ tick: number; key: string }[]>([]);
  micros = $state<number | null>(null);
  busy = $state(false);
  error = $state<string | null>(null);
  /** Analysis of the score's own chords (function colors and degrees). */
  scoreWhy = $state<(HarmonyWhy | undefined)[]>([]);

  instrument = $state("piano");
  leftHand = $state<LeftHand>(loadPrefs().leftHand ?? "bass");
  diagrams = $state<(ChordDiagram | null)[]>([]);
  /** Chord clicked in the strip (shown while paused). */
  picked = $state<number | null>(null);

  private scoreId: string | null = null;
  private chose = false;
  private shapesFor = "";
  private run = 0;

  /** The chords in use. */
  get chords(): ShownChord[] {
    if (this.source === "score") {
      return player.harmony.map((c, i) => ({ ...c, why: this.scoreWhy[i] }));
    }
    return this.suggestions[this.selected] ?? [];
  }

  /** Follows the open score: new score → fresh state; score chords arriving → use them. */
  async sync(scoreId: string | null, ready: boolean, scoreChords: number): Promise<void> {
    if (!ready || !scoreId) return;
    if (scoreId !== this.scoreId) {
      this.scoreId = scoreId;
      this.chose = false;
      this.suggestions = [];
      this.keys = [];
      this.micros = null;
      this.picked = null;
      this.error = null;
      this.scoreWhy = [];
      this.shapesFor = "";
      this.source = scoreChords ? "score" : "create";
      await (this.source === "score" ? this.apply() : this.generate());
    } else if (scoreChords && !this.chose && this.source !== "score") {
      this.source = "score";
      await this.apply();
    }
  }

  async setSource(source: HarmonySource): Promise<void> {
    this.chose = true;
    this.source = source;
    if (source === "score") await this.apply();
    else await this.generate();
  }

  async setStyle(style: HarmonyStyle): Promise<void> {
    this.style = style;
    this.savePrefs();
    await this.generate();
  }

  async setDensity(density: HarmonyDensity): Promise<void> {
    this.density = density;
    this.savePrefs();
    await this.generate();
  }

  async setKey(key: string): Promise<void> {
    this.key = key;
    await (this.source === "score" ? this.apply() : this.generate());
  }

  async select(i: number): Promise<void> {
    this.selected = i;
    await this.apply();
  }

  async setLeftHand(left: LeftHand): Promise<void> {
    this.leftHand = left;
    this.savePrefs();
    await this.refreshShapes();
  }

  /** Runs the harmonizer (or reharmonizer) on the loaded score. */
  async generate(): Promise<void> {
    if (!hasBackend() || !player.song) return;
    if (this.source === "score") return this.apply();
    if (this.source === "reharm" && !player.harmony.length) {
      this.source = "create";
    }
    const run = ++this.run;
    this.busy = true;
    this.error = null;
    try {
      const res = await api.harmonize({
        mode: this.source === "reharm" ? "reharm" : "create",
        style: this.style,
        density: this.density,
        key: this.key === "auto" ? null : this.key,
        bars: (player.timeline?.measures ?? []).map((m) => Math.round(m.q * player.ppq)),
        chords: this.source === "reharm" ? player.harmony : [],
      });
      if (run !== this.run) return;
      this.suggestions = res.suggestions;
      this.keys = res.keys;
      this.micros = res.micros;
      this.selected = 0;
      await this.apply();
    } catch (e) {
      if (run === this.run) this.error = e instanceof Error ? e.message : String(e);
    } finally {
      if (run === this.run) this.busy = false;
    }
  }

  /** Hands the chords in use to the player (accompaniment) and plans the hand shapes. */
  private async apply(): Promise<void> {
    this.picked = null;
    if (this.source === "score" && player.harmony.length && hasBackend()) {
      const symbols = player.harmony.map((c) => c.symbol);
      const r = await api
        .harmonyAnalyse(symbols, this.key === "auto" ? null : this.key)
        .catch(() => null);
      if (r) {
        this.keys = r.key ? [{ tick: 0, key: r.key }] : [];
        this.scoreWhy = r.items.map((a) =>
          a.symbol
            ? {
                key: r.key ?? "",
                degree: a.degree ?? "?",
                function: a.function,
                relation: a.relation,
                support: [],
                fit: -1,
                motion: null,
                substitution: null,
              }
            : undefined,
        );
      }
    }
    await player.useChords(this.chords.map(({ tick, ticks, symbol }) => ({ tick, ticks, symbol })));
    await this.refreshShapes();
  }

  /** Plans the instrument shapes for the chords in use, as heard (transposed). */
  async refreshShapes(): Promise<void> {
    const symbols = this.chords.map((c) => transposeSymbol(c.symbol, player.transpose));
    const key = JSON.stringify([symbols, this.instrument, this.leftHand]);
    if (key === this.shapesFor) return;
    this.shapesFor = key;
    if (!symbols.length || !hasBackend()) {
      this.diagrams = [];
      return;
    }
    try {
      const d = await api.chordShapes(symbols, this.instrument, { left: this.leftHand });
      if (this.shapesFor === key) this.diagrams = d;
    } catch {
      this.diagrams = [];
    }
  }

  private savePrefs(): void {
    try {
      const p: Prefs = { style: this.style, density: this.density, leftHand: this.leftHand };
      localStorage.setItem(PREFS, JSON.stringify(p));
    } catch {
      /* private mode: preferences are a convenience */
    }
  }
}

export const harmony = new HarmonyStore();
