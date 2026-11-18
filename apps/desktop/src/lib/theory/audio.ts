/**
 * Playing lesson examples. Everything goes through the engine's preview channel; without
 * the app backend (plain browser) the examples are silent but the UI still animates.
 */
import { hasBackend, lessonApi, type LessonNote } from "../ipc";

/** GM programs (0-based) used by default. */
export const PIANO = 0;

/** Plays notes; resolves with the length in ms. Errors are logged, never thrown at the UI. */
export async function play(notes: LessonNote[], program = PIANO): Promise<number> {
  const length = Math.max(0, ...notes.map((n) => n.startMs + n.durMs));
  if (!hasBackend()) return length;
  try {
    return await lessonApi.play(notes, program);
  } catch (e) {
    console.warn("lesson audio", e);
    return length;
  }
}

export async function playMidi(midiBase64: string, program = PIANO): Promise<number> {
  if (!hasBackend()) return 0;
  try {
    return await lessonApi.playMidi(midiBase64, program);
  } catch (e) {
    console.warn("lesson audio", e);
    return 0;
  }
}

export function stop(): void {
  if (hasBackend()) void lessonApi.stop().catch(() => {});
}

/** One note (a key press). */
export const note = (key: number, durMs = 700): LessonNote[] => [{ startMs: 0, durMs, key }];

/** Notes one after another, `stepMs` apart. */
export function melodic(keys: number[], stepMs = 550, durMs = 500): LessonNote[] {
  return keys.map((key, i) => ({ startMs: i * stepMs, durMs, key }));
}

/** Notes together (a chord), optionally starting at `at`. */
export function harmonic(keys: number[], durMs = 1100, at = 0): LessonNote[] {
  return keys.map((key) => ({ startMs: at, durMs, key, velocity: 80 }));
}

/** Chords in sequence at `bpm`, `beats` each: notes plus each chord's start time. */
export function chordSequence(
  chords: number[][],
  bpm = 90,
  beats = 2,
): { notes: LessonNote[]; starts: number[] } {
  const len = (60_000 / bpm) * beats;
  const starts = chords.map((_, i) => Math.round(i * len));
  const notes = chords.flatMap((c, i) => [
    // Bass an octave below the root, then the chord.
    { startMs: starts[i]!, durMs: Math.round(len * 0.95), key: c[0]! - 12, velocity: 85 },
    ...harmonic(c, Math.round(len * 0.95), starts[i]),
  ]);
  return { notes, starts };
}

/**
 * Runs `step(i)` at each start time (to highlight what is sounding) and `done()` at the end.
 * Returns a cancel function.
 */
export function schedule(
  starts: number[],
  totalMs: number,
  step: (i: number) => void,
  done: () => void,
): () => void {
  const timers = starts.map((t, i) => setTimeout(() => step(i), t));
  timers.push(setTimeout(done, totalMs));
  return () => timers.forEach(clearTimeout);
}
