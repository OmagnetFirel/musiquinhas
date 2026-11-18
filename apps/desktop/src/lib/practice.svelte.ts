/**
 * Practice mode state: options, the live run (microphone level, tempo, judgements) and
 * the result of the last run.
 */
import {
  onPractice,
  practiceApi,
  type PracticeLive,
  type PracticeResult,
  type Verdict,
} from "./ipc";
import { player } from "./player.svelte";
import { baseId, expectedNotes, partStaves } from "./practice/notes";
import { toMei } from "./verovio/client";
import { instrumentName } from "./instruments";

export interface Counts {
  hit: number;
  timing: number;
  wrong: number;
  missed: number;
}

const NOTE_NAMES = ["Dó", "Dó♯", "Ré", "Mi♭", "Mi", "Fá", "Fá♯", "Sol", "Lá♭", "Lá", "Si♭", "Si"];

export function noteName(midi: number): string {
  const m = Math.round(midi);
  return `${NOTE_NAMES[((m % 12) + 12) % 12]}${Math.floor(m / 12) - 1}`;
}

class PracticeStore {
  part = $state<string | null>(null);
  followTempo = $state(true);
  waitForMe = $state(false);
  countIn = $state(true);

  running = $state(false);
  starting = $state(false);
  device = $state<string | null>(null);
  live = $state<PracticeLive | null>(null);
  /** Latest verdict per engraved note (base id). */
  verdicts = $state<Record<string, Verdict>>({});
  counts = $state<Counts>({ hit: 0, timing: 0, wrong: 0, missed: 0 });
  expectedCount = $state(0);
  result = $state<PracticeResult | null>(null);
  error = $state<string | null>(null);

  private listening = false;

  private async listen(): Promise<void> {
    if (this.listening) return;
    this.listening = true;
    await onPractice({
      judgement: (j) => {
        this.verdicts[baseId(j.id)] = j.verdict;
        if (j.verdict === "hit") this.counts.hit++;
        else if (j.verdict === "early" || j.verdict === "late") this.counts.timing++;
        else if (j.verdict === "wrong_pitch") this.counts.wrong++;
        else this.counts.missed++;
      },
      live: (l) => (this.live = l),
      finished: () => void this.stop(),
    });
  }

  /** Parts available to play (engine track groups of the loaded score). */
  get parts(): string[] {
    return player.parts.map((p) => p.name);
  }

  async start(): Promise<void> {
    const score = player.score;
    if (!score || !player.song || player.mode !== "score") {
      this.error = "Abra uma partitura primeiro";
      return;
    }
    this.error = null;
    this.result = null;
    this.starting = true;
    try {
      await this.listen();
      const partName = this.part ?? this.parts[0] ?? null;
      const part = player.parts.find((p) => p.name === partName);
      if (!part) throw new Error("Escolha a parte que você vai tocar");
      this.part = part.name;
      const mei = score.mei ?? (await toMei(score.musicxml));
      const doc = new DOMParser().parseFromString(mei, "application/xml");
      const staves =
        partStaves(doc).find((p) => p.name === part.name)?.staves ??
        partStaves(doc)[player.parts.indexOf(part)]?.staves ??
        [];
      const notes = expectedNotes(mei, player.timemap, staves, player.ppq, player.transpose);
      if (!notes.length) throw new Error("Essa parte não tem notas para praticar");
      this.verdicts = {};
      this.counts = { hit: 0, timing: 0, wrong: 0, missed: 0 };
      this.expectedCount = notes.length;
      this.device = await practiceApi.start({
        scoreId: score.id,
        notes,
        tracks: part.tracks,
        ppq: player.ppq,
        followTempo: this.followTempo,
        waitForMe: this.waitForMe,
        countIn: this.countIn,
        instrument: `${part.name} (${instrumentName(part.program)})`,
        writtenBpm: player.song.bpm > 0 ? player.song.bpm : null,
      });
      this.running = true;
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    } finally {
      this.starting = false;
    }
  }

  async stop(): Promise<void> {
    if (!this.running) return;
    this.running = false;
    try {
      this.result = await practiceApi.stop();
    } catch (e) {
      this.error = String(e);
    }
    this.live = null;
  }
}

export const practice = new PracticeStore();
