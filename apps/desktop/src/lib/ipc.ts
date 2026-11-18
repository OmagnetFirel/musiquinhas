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

export interface ScoreOrigin {
  file: string;
  page_count: number;
  page: number | null;
  region: [number, number, number, number] | null;
}

export interface ScoreDetail extends ScoreSummary {
  musicxml: string;
  mei: string | null;
  origin: ScoreOrigin | null;
}

export type PdfKind = "score" | "chord_chart" | "book";

export interface PdfInspection {
  pageCount: number;
  kind: PdfKind;
  confidence: number;
  reasons: string[];
  raster: boolean;
  pagesWithStaves: number[];
}

export interface OmrStatus {
  installed: boolean;
  ocrReady: boolean;
  version: string;
  downloadBytes: number;
  installing: boolean;
}

export interface ModuleProgress {
  stage: "download" | "extract" | "ocr" | "done";
  received: number;
  total: number;
}

export interface JobProgress {
  job: number;
  stage: "prepare" | "rasterize" | "omr" | "save" | "done";
  progress: number;
  detail: string | null;
}

export interface JobDone {
  job: number;
  scoreId: string | null;
  chartId: string | null;
  duplicate: boolean;
  error: string | null;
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

  pdfInspect: (path: string) => invoke<PdfInspection>("pdf_inspect", { path }),
  pdfPageImage: (path: string, page: number, width: number) =>
    invoke<string>("pdf_page_image", { path, page, width }),
  scoreOriginalImage: (id: string, page: number, width: number) =>
    invoke<string>("score_original_image", { id, page, width }),
  omrStatus: () => invoke<OmrStatus>("omr_status"),
  omrInstall: () => invoke<void>("omr_install"),
  omrUninstall: () => invoke<void>("omr_uninstall"),
  pdfImport: (path: string, page: number | null, region: [number, number, number, number] | null) =>
    invoke<number>("pdf_import", { path, page, region }),
  importCancel: (job: number) => invoke<void>("import_cancel", { job }),
  saveReview: (id: string, mei: string, reviewed: boolean, title: string | null) =>
    invoke<void>("score_save_review", { id, mei, reviewed, title }),

  chartImport: (path: string) => invoke<number>("chart_import", { path }),
  chartList: () => invoke<ChartSummary[]>("chart_list"),
  chartGet: (id: string) => invoke<ChordChart>("chart_get", { id }),
  chartSave: (chart: ChordChart) => invoke<ChordChart>("chart_save", { chart }),
  chartDelete: (id: string) => invoke<void>("chart_delete", { id }),
  chartOriginalImage: (id: string, page: number, width: number) =>
    invoke<string>("chart_original_image", { id, page, width }),
  harmonyAnalyse: (symbols: string[], key: string | null) =>
    invoke<HarmonyResult>("harmony_analyse", { symbols, key }),
  chartPlay: (accompaniment: Accompaniment, bpm: number, meter: [number, number]) =>
    invoke<SongInfo>("chart_play", { accompaniment, bpm, meter }),
  accompany: (accompaniment: Accompaniment | null) =>
    invoke<SongInfo>("player_accompany", { accompaniment }),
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

export function onModule(
  progress: (p: ModuleProgress) => void,
  done: (ok: boolean, error: string | null) => void,
): Promise<UnlistenFn[]> {
  return Promise.all([
    listen<ModuleProgress>("module://progress", (e) => progress(e.payload)),
    listen<{ ok: boolean; error: string | null }>("module://done", (e) =>
      done(e.payload.ok, e.payload.error),
    ),
  ]);
}

export function onImportJob(
  progress: (p: JobProgress) => void,
  done: (d: JobDone) => void,
): Promise<UnlistenFn[]> {
  return Promise.all([
    listen<JobProgress>("import://progress", (e) => progress(e.payload)),
    listen<JobDone>("import://done", (e) => done(e.payload)),
  ]);
}

// ---- Chord charts ----------------------------------------------------------------------

export interface PlacedChord {
  symbol: string;
  char_offset: number;
  beats: number;
  unknown: boolean;
}

export interface ChordLine {
  lyrics: string;
  chords: PlacedChord[];
}

export interface ChordSection {
  name: string | null;
  lines: ChordLine[];
}

export interface ChordChart {
  meta: { id: string; created_at: string; updated_at: string; deleted_at: string | null };
  title: string;
  composer: string | null;
  key: string | null;
  bpm: number;
  time_signature: [number, number];
  pattern: string;
  program: number;
  file_hash: string;
  origin: ScoreOrigin | null;
  review_status: ReviewStatus;
  sections: ChordSection[];
}

export interface ChartSummary {
  id: string;
  title: string;
  composer: string | null;
  reviewStatus: ReviewStatus;
  updatedAt: string;
}

export interface ChordAnalysis {
  symbol: string | null;
  function: "tonic" | "subdominant" | "dominant" | null;
  relation: "diatonic" | "secondary_dominant" | "borrowed" | null;
  degree: string | null;
}

export interface HarmonyResult {
  key: string | null;
  items: ChordAnalysis[];
}

export interface Accompaniment {
  events: { tick: number; ticks: number; symbol: string }[];
  pattern: string;
  program: number;
}

// ---- Practice ------------------------------------------------------------------------

export type Verdict = "hit" | "early" | "late" | "wrong_pitch" | "missed";

export interface PracticeStats {
  total: number;
  judged: number;
  hits: number;
  early: number;
  late: number;
  wrong: number;
  missed: number;
  accuracy: number;
  timing: number;
}

export interface PracticeOptions {
  scoreId: string;
  notes: { tick: number; pitch: number; id: string; measure: number }[];
  tracks: number[];
  ppq: number;
  followTempo: boolean;
  waitForMe: boolean;
  countIn: boolean;
  instrument: string;
  /** The score's written tempo, for the "reached the original tempo" milestone. */
  writtenBpm: number | null;
}

export interface PracticeResult {
  sessionId: string | null;
  stats: PracticeStats;
  durationS: number;
  bpm: number;
}

export interface JudgementEvent {
  index: number;
  id: string;
  verdict: Verdict;
  played: number | null;
  expected: number;
  errorBeats: number;
}

export interface PracticeLive {
  levelDb: number;
  speed: number;
  waiting: boolean;
  pitch: number | null;
}

export const practiceApi = {
  start: (opts: PracticeOptions) => invoke<string>("practice_start", { opts }),
  stop: () => invoke<PracticeResult>("practice_stop"),
};

export function onPractice(handlers: {
  judgement: (j: JudgementEvent) => void;
  live: (l: PracticeLive) => void;
  finished: () => void;
}): Promise<UnlistenFn[]> {
  return Promise.all([
    listen<JudgementEvent>("practice://judgement", (e) => handlers.judgement(e.payload)),
    listen<PracticeLive>("practice://live", (e) => handlers.live(e.payload)),
    listen("practice://finished", () => handlers.finished()),
  ]);
}

// ---- Metrics (phase 5) ----

/** Calendar day as "YYYY-MM-DD" (local day). */
export type IsoDate = string;

export type MilestoneKind =
  "first_session" | "reached_original_tempo" | "full_run_through" | "high_accuracy";

export interface MilestoneView {
  scoreId: string;
  kind: MilestoneKind;
  date: IsoDate;
  /** BPM for the tempo milestone, accuracy (0..1) for the accuracy one. */
  value: number | null;
}

export interface MetricsOverview {
  today: IsoDate;
  from: IsoDate;
  days: { date: IsoDate; minutes: number; sessions: number; level: number }[];
  weeks: { start: IsoDate; minutes: number }[];
  scores: { scoreId: string; minutes: number; sessions: number; last: IsoDate }[];
  totals: { minutes: number; sessions: number; days: number; scores: number };
  milestones: MilestoneView[];
}

export interface Passage {
  from: number;
  to: number;
  judged: number;
  right: number;
  accuracy: number;
}

export interface ScoreMetrics {
  scoreId: string;
  minutes: number;
  sessions: number;
  tempo: { date: IsoDate; bpm: number; accuracy: number | null }[];
  targetBpm: number | null;
  firstBpm: number | null;
  bestBpm: number | null;
  passages: Passage[];
  passageSessions: number;
  milestones: MilestoneView[];
}

/** Local UTC offset in minutes, east positive (JavaScript reports it the other way). */
export const localOffsetMin = (): number => -new Date().getTimezoneOffset();

export const metricsApi = {
  overview: () => invoke<MetricsOverview>("metrics_overview", { offsetMin: localOffsetMin() }),
  score: (scoreId: string) =>
    invoke<ScoreMetrics>("metrics_score", { scoreId, offsetMin: localOffsetMin() }),
  seed: () => invoke<number>("metrics_seed", { offsetMin: localOffsetMin() }),
  clearSimulated: () => invoke<number>("metrics_clear_simulated"),
};

// ---- Theory lessons (phase 6) ----

export interface LessonNote {
  startMs: number;
  durMs: number;
  key: number;
  velocity?: number;
}

/** Short examples on the engine's preview channel; the loaded score only pauses. */
export const lessonApi = {
  play: (notes: LessonNote[], program: number) => invoke<number>("lesson_play", { notes, program }),
  playMidi: (midiBase64: string, program: number) =>
    invoke<number>("lesson_play_midi", { midiBase64, program }),
  stop: () => invoke<void>("lesson_stop"),
};
