import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** Mirrors `AppInfo` in src-tauri/src/commands.rs. */
export interface AppInfo {
  version: string;
  schemaVersion: number;
  scoreCount: number;
  dataDir: string;
}

export type ScoreSource = "pdf" | "music_xml" | "chord_chart";
export type ReviewStatus = "needs_review" | "reviewed";

export interface ScoreSummary {
  id: string;
  title: string;
  composer: string | null;
  source: ScoreSource;
  reviewStatus: ReviewStatus;
  updatedAt: string;
}

export interface ScoreDetail extends ScoreSummary {
  musicxml: string;
}

export interface TrackInfo {
  index: number;
  name: string;
  channel: number;
  program: number;
}

export interface SongInfo {
  ppq: number;
  endTick: number;
  durationMs: number;
  bpm: number;
  meter: [number, number];
  tracks: TrackInfo[];
}

export interface PositionEvent {
  tick: number;
  playing: boolean;
  countingIn: boolean;
  bpm: number;
}

export interface AudioStatus {
  available: boolean;
  error: string | null;
  device: string | null;
  sampleRate: number | null;
  bufferFrames: number | null;
  latencyMs: number | null;
  synthReady: boolean;
  soundfont: string | null;
}

export const hasBackend = isTauri;

export async function getAppInfo(): Promise<AppInfo | null> {
  if (!isTauri()) return null; // plain `vite` in a browser: no backend
  return invoke<AppInfo>("app_info");
}

export const api = {
  importScore: (path: string) =>
    invoke<{ score: ScoreSummary; duplicate: boolean }>("import_score", { path }),
  listScores: () => invoke<ScoreSummary[]>("list_scores"),
  getScore: (id: string) => invoke<ScoreDetail>("get_score", { id }),
  deleteScore: (id: string) => invoke<void>("delete_score", { id }),

  load: (midiBase64: string) => invoke<SongInfo>("player_load", { midiBase64 }),
  play: () => invoke<void>("player_play"),
  pause: () => invoke<void>("player_pause"),
  stop: () => invoke<void>("player_stop"),
  seek: (tick: number) => invoke<void>("player_seek", { tick }),
  setSpeed: (speed: number) => invoke<void>("player_set_speed", { speed }),
  setTranspose: (semitones: number) => invoke<void>("player_set_transpose", { semitones }),
  setProgram: (track: number, program: number) =>
    invoke<void>("player_set_program", { track, program }),
  setMute: (track: number, muted: boolean) => invoke<void>("player_set_mute", { track, muted }),
  setSolo: (track: number, solo: boolean) => invoke<void>("player_set_solo", { track, solo }),
  setLoop: (start: number | null, end: number | null) =>
    invoke<void>("player_set_loop", { start, end }),
  setMetronome: (on: boolean) => invoke<void>("player_set_metronome", { on }),
  setCountIn: (on: boolean) => invoke<void>("player_set_count_in", { on }),

  audioStatus: () => invoke<AudioStatus>("audio_status"),
};

export function onPosition(cb: (p: PositionEvent) => void): Promise<UnlistenFn> {
  return listen<PositionEvent>("player://position", (e) => cb(e.payload));
}

export function onEnded(cb: () => void): Promise<UnlistenFn> {
  return listen("player://ended", () => cb());
}

export function onAudio(cb: (ok: boolean, message?: string) => void): Promise<UnlistenFn[]> {
  return Promise.all([
    listen("audio://ready", () => cb(true)),
    listen<string>("audio://error", (e) => cb(false, e.payload)),
  ]);
}
