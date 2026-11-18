/**
 * Music theory helpers for the lessons: note names, intervals, major scales, the major
 * harmonic field with its functions (three colors: tonic, subdominant, dominant) and the
 * circle of fifths. Pure functions; PT-BR names for display.
 */
import type { HarmonicFunction } from "../music/chords";

const LETTER_PC: Record<string, number> = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };
const LETTERS = ["C", "D", "E", "F", "G", "A", "B"] as const;
/** Solfège names (Dó, Ré, Mi…) by letter. */
export const SOLFEGE: Record<string, string> = {
  C: "Dó",
  D: "Ré",
  E: "Mi",
  F: "Fá",
  G: "Sol",
  A: "Lá",
  B: "Si",
};

export interface Note {
  letter: string;
  /** −2..2 (bb, b, natural, #, x). */
  accidental: number;
  octave: number;
  midi: number;
}

/** "C4", "F#3", "Bb5", "Ebb4" (scientific pitch: C4 = MIDI 60). */
export function parseNote(s: string): Note | null {
  const m = /^([A-Ga-g])(##|#|x|bb|b)?(-?\d)$/.exec(s.trim());
  if (!m) return null;
  const letter = m[1]!.toUpperCase();
  const accidental = { "": 0, "#": 1, x: 2, "##": 2, b: -1, bb: -2 }[m[2] ?? ""] ?? 0;
  const octave = Number(m[3]);
  return { letter, accidental, octave, midi: (octave + 1) * 12 + LETTER_PC[letter]! + accidental };
}

const ACC_SIGN: Record<number, string> = { [-2]: "𝄫", [-1]: "♭", 0: "", 1: "♯", 2: "𝄪" };

/** "Dó", "Fá♯", "Si♭" (and with the octave: "Dó4"). */
export function noteLabel(n: Note, withOctave = false): string {
  return `${SOLFEGE[n.letter]}${ACC_SIGN[n.accidental]}${withOctave ? n.octave : ""}`;
}

/** Letter name for chord symbols: "C", "F#", "Bb". */
export function letterName(letter: string, accidental: number): string {
  return letter + (accidental > 0 ? "#".repeat(accidental) : "b".repeat(-accidental));
}

/** Black keys (pitch classes 1, 3, 6, 8, 10). */
export const isBlack = (midi: number): boolean =>
  [1, 3, 6, 8, 10].includes(((midi % 12) + 12) % 12);

/** Solfège name of a MIDI note, sharps for black keys ("Dó♯"). */
export function midiLabel(midi: number): string {
  const names = ["Dó", "Dó♯", "Ré", "Ré♯", "Mi", "Fá", "Fá♯", "Sol", "Sol♯", "Lá", "Lá♯", "Si"];
  return names[((midi % 12) + 12) % 12]!;
}

export interface Interval {
  /** Short name ("3M"). */
  short: string;
  /** Full PT-BR name ("terça maior"). */
  name: string;
  semitones: number;
  /** Steps between letter names (third = 2). */
  steps: number;
}

export const INTERVALS: Interval[] = [
  { short: "2m", name: "segunda menor", semitones: 1, steps: 1 },
  { short: "2M", name: "segunda maior", semitones: 2, steps: 1 },
  { short: "3m", name: "terça menor", semitones: 3, steps: 2 },
  { short: "3M", name: "terça maior", semitones: 4, steps: 2 },
  { short: "4J", name: "quarta justa", semitones: 5, steps: 3 },
  { short: "4A", name: "quarta aumentada (trítono)", semitones: 6, steps: 3 },
  { short: "5J", name: "quinta justa", semitones: 7, steps: 4 },
  { short: "6m", name: "sexta menor", semitones: 8, steps: 5 },
  { short: "6M", name: "sexta maior", semitones: 9, steps: 5 },
  { short: "7m", name: "sétima menor", semitones: 10, steps: 6 },
  { short: "7M", name: "sétima maior", semitones: 11, steps: 6 },
  { short: "8J", name: "oitava justa", semitones: 12, steps: 7 },
];

/** The note an interval above `root`, correctly spelled (C4 + 3m = Eb4, not D#4). */
export function above(root: Note, iv: Interval): Note {
  const li = LETTERS.indexOf(root.letter as (typeof LETTERS)[number]);
  const letter = LETTERS[(li + iv.steps) % 7]!;
  const octave = root.octave + Math.floor((li + iv.steps) / 7);
  const natural = (octave + 1) * 12 + LETTER_PC[letter]!;
  const midi = root.midi + iv.semitones;
  return { letter, accidental: midi - natural, octave, midi };
}

const SCALE_IVS = ["2M", "3M", "4J", "5J", "6M", "7M"].map((s) =>
  INTERVALS.find((i) => i.short === s)!,
);

/** The seven notes of the major scale from `tonic` (spelled with one letter each). */
export function majorScale(tonic: Note): Note[] {
  return [tonic, ...SCALE_IVS.map((iv) => above(tonic, iv))];
}

export type Quality = "maior" | "menor" | "diminuto";

export interface Degree {
  /** 1..7 */
  n: number;
  /** "I", "ii", "vii°" (with "7" for tetrads: "V7", "ii7", "viiø7"). */
  roman: string;
  /** "C", "Dm", "Bdim" / "G7", "Bm7(b5)". */
  symbol: string;
  quality: Quality;
  fn: HarmonicFunction;
  /** Chord tones as MIDI notes, root position around the tonic's octave. */
  notes: number[];
}

const ROMAN = ["I", "II", "III", "IV", "V", "VI", "VII"];
/** Functions of the major-mode degrees (I iii vi tonic; ii IV subdominant; V vii° dominant). */
export const DEGREE_FUNCTION: HarmonicFunction[] = [
  "tonic",
  "subdominant",
  "tonic",
  "subdominant",
  "dominant",
  "tonic",
  "dominant",
];

/** The harmonic field of a major key: triads (or tetrads) on each degree. */
export function harmonicField(tonic: Note, tetrads = false): Degree[] {
  const scale = majorScale(tonic);
  return scale.map((root, i) => {
    const third = scale[(i + 2) % 7]!;
    const fifth = scale[(i + 4) % 7]!;
    const seventh = scale[(i + 6) % 7]!;
    // Stack the chord tones upward from the root.
    const up = (n: Note) => {
      let m = n.midi;
      while (m <= root.midi) m += 12;
      return m;
    };
    const t = [root.midi, up(third), up(fifth)];
    const q3 = (t[1]! - t[0]!) % 12;
    const q5 = (t[2]! - t[0]!) % 12;
    const quality: Quality = q5 === 6 ? "diminuto" : q3 === 4 ? "maior" : "menor";
    const notes = tetrads ? [...t, up(seventh)] : t;
    const name = letterName(root.letter, root.accidental);
    const seventhIv = tetrads ? (notes[3]! - notes[0]!) % 12 : 0;
    let symbol: string;
    let roman = ROMAN[i]!;
    if (quality !== "maior") roman = roman.toLowerCase();
    if (!tetrads) {
      symbol = name + (quality === "menor" ? "m" : quality === "diminuto" ? "°" : "");
      if (quality === "diminuto") roman += "°";
    } else if (quality === "diminuto") {
      symbol = `${name}m7(b5)`;
      roman += "ø7";
    } else {
      const maj7 = seventhIv === 11;
      symbol = name + (quality === "menor" ? "m7" : maj7 ? "7M" : "7");
      roman += maj7 ? "7M" : "7";
    }
    return { n: i + 1, roman, symbol, quality, fn: DEGREE_FUNCTION[i]!, notes };
  });
}

export const FUNCTION_LABEL: Record<HarmonicFunction, string> = {
  tonic: "Tônica",
  subdominant: "Subdominante",
  dominant: "Dominante",
};

/**
 * A progression written in degrees ("I vi IV V7 I") in a major key. "7" asks for the
 * diatonic tetrad of that degree. Unknown tokens are skipped (and reported by the lesson
 * linter test).
 */
export function progression(tonic: Note, degrees: string): Degree[] {
  const triads = harmonicField(tonic);
  const tetrads = harmonicField(tonic, true);
  const out: Degree[] = [];
  for (const tok of degrees.split(/\s+/).filter(Boolean)) {
    const m = /^(vii|iii|ii|iv|vi|v|i)(°|ø)?(7)?$/i.exec(tok);
    if (!m) continue;
    const idx = ["i", "ii", "iii", "iv", "v", "vi", "vii"].indexOf(m[1]!.toLowerCase());
    out.push((m[3] ? tetrads : triads)[idx]!);
  }
  return out;
}

/** Circle of fifths, clockwise from C: major keys and their relative minors (spelling as usual). */
export const CIRCLE: { major: string; minor: string; accidentals: number }[] = [
  { major: "C", minor: "Am", accidentals: 0 },
  { major: "G", minor: "Em", accidentals: 1 },
  { major: "D", minor: "Bm", accidentals: 2 },
  { major: "A", minor: "F#m", accidentals: 3 },
  { major: "E", minor: "C#m", accidentals: 4 },
  { major: "B", minor: "G#m", accidentals: 5 },
  { major: "F#", minor: "D#m", accidentals: 6 },
  { major: "Db", minor: "Bbm", accidentals: -5 },
  { major: "Ab", minor: "Fm", accidentals: -4 },
  { major: "Eb", minor: "Cm", accidentals: -3 },
  { major: "Bb", minor: "Gm", accidentals: -2 },
  { major: "F", minor: "Dm", accidentals: -1 },
];

/**
 * Function of each circle position relative to the selected major key (index `key`):
 * the I-IV-V triads sit next to each other on the outer ring, the relative minors
 * (vi, ii, iii) on the inner ring, vii° right after V.
 */
export function circleFunctions(key: number): {
  outer: (string | null)[];
  inner: (string | null)[];
} {
  const outer: (string | null)[] = new Array<string | null>(12).fill(null);
  const inner: (string | null)[] = new Array<string | null>(12).fill(null);
  const at = (d: number) => (key + d + 12) % 12;
  outer[at(0)] = "I";
  outer[at(-1)] = "IV";
  outer[at(1)] = "V";
  inner[at(0)] = "vi";
  inner[at(-1)] = "ii";
  inner[at(1)] = "iii";
  inner[at(2)] = "vii°";
  return { outer, inner };
}

export function functionOfRoman(roman: string): HarmonicFunction | null {
  const base = roman.replace(/[°ø7M]/g, "").toLowerCase();
  const i = ["i", "ii", "iii", "iv", "v", "vi", "vii"].indexOf(base);
  return i < 0 ? null : DEGREE_FUNCTION[i]!;
}

/** Tonic note (octave 4) of a circle entry or key name: "F#" → F#4, "Bb" → Bb3 if above G4. */
export function keyTonic(name: string): Note {
  const n = parseNote(`${name.replace(/m$/, "")}4`) ?? parseNote("C4")!;
  return n.midi > 67 ? parseNote(`${name.replace(/m$/, "")}3`)! : n;
}

/** A sounding chord for a minor key name ("Am"): minor triad on its root. */
export function minorTriad(name: string): number[] {
  const r = keyTonic(name).midi;
  return [r, r + 3, r + 7];
}

/** Lesson option value ("tonica", "subdominante", "dominante") → function. */
export function fnFromPt(s: string | undefined): HarmonicFunction | null {
  const k = (s ?? "").normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
  return k === "tonica"
    ? "tonic"
    : k === "subdominante"
      ? "subdominant"
      : k === "dominante"
        ? "dominant"
        : null;
}

/** Display spelling: "F#" → "F♯", "Bbm" → "B♭m", "Bm7(b5)" keeps its "(b5)". */
export function prettyChord(s: string): string {
  return s.replace(/#/g, "♯").replace(/(?<=^[A-G])b/, "♭");
}
