/**
 * Practice mode state: options, the live run (input level, tempo, judgements) and the
 * result of the last run.
 */
import {
  hasBackend,
  onPractice,
  practiceApi,
  type PracticeLive,
  type PracticeResult,
  type Verdict,
} from "./ipc";
import { player } from "./player.svelte";
import { baseId, expectedNotes, partStaves } from "./practice/notes";
import { selectHand, type Hand } from "./practice/hands";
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

const INPUT_KEY = "musiquinhas.practice.input";

function savedInput(): string | null {
  try {
    return localStorage.getItem(INPUT_KEY);
  } catch {
    return null;
  }
}

const PLAY_ALONG_KEY = "musiquinhas.practice.playAlong";

function savedPlayAlong(): boolean | null {
  try {
    const v = localStorage.getItem(PLAY_ALONG_KEY);
    return v === null ? null : v === "1";
  } catch {
    return null;
  }
}

const HAND_LABEL: Record<Hand, string> = {
  both: "As duas mãos",
  upper: "Mão direita",
  lower: "Mão esquerda",
};

class PracticeStore {
  part = $state<string | null>(null);
  /** Which staff of a multi-staff part (piano) the musician plays; the app plays the rest. */
  hand = $state<Hand>("both");
  /** MIDI input name; `null` = microphone. */
  input = $state<string | null>(savedInput());
  midiInputs = $state<string[]>([]);
  loadingInputs = $state(false);
  followTempo = $state(true);
  waitForMe = $state(false);
  countIn = $state(true);
  /** Whether the music plays while practicing; `null` = not chosen yet. */
  private playAlongChoice = $state<boolean | null>(savedPlayAlong());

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
      restart: () => this.clearMarks(),
    });
  }

  private clearMarks(): void {
    this.verdicts = {};
    this.counts = { hit: 0, timing: 0, wrong: 0, missed: 0 };
  }

  /**
   * Starts over: while practicing, back to where the run began with every mark cleared;
   * otherwise clears the marks and goes back to the beginning of the score.
   */
  async restart(): Promise<void> {
    this.error = null;
    if (this.running) {
      try {
        await practiceApi.restart();
      } catch (e) {
        this.error = String(e);
      }
      return;
    }
    this.clearMarks();
    this.result = null;
    await player.stop();
  }

  setInput(name: string | null): void {
    this.input = name;
    try {
      if (name === null) localStorage.removeItem(INPUT_KEY);
      else localStorage.setItem(INPUT_KEY, name);
    } catch {
      // Remembering the choice is a convenience only.
    }
  }

  /** Lists the MIDI instruments connected now. */
  async refreshInputs(): Promise<void> {
    if (!hasBackend()) return;
    this.loadingInputs = true;
    try {
      this.midiInputs = await practiceApi.midiInputs();
    } catch {
      this.midiInputs = [];
    } finally {
      this.loadingInputs = false;
    }
  }

  /**
   * The music plays along unless the musician turned it off. Not chosen yet: off with a
   * MIDI instrument (it makes its own sound), on with the microphone.
   */
  get playAlong(): boolean {
    return this.playAlongChoice ?? this.midiInput === null;
  }

  setPlayAlong(on: boolean): void {
    this.playAlongChoice = on;
    try {
      localStorage.setItem(PLAY_ALONG_KEY, on ? "1" : "0");
    } catch {
      // Remembering the choice is a convenience only.
    }
  }

  /** The chosen MIDI input, if it is still connected (otherwise the microphone). */
  get midiInput(): string | null {
    return this.input !== null && this.midiInputs.includes(this.input) ? this.input : null;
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
      const partStaff =
        partStaves(doc).find((p) => p.name === part.name)?.staves ??
        partStaves(doc)[player.parts.indexOf(part)]?.staves ??
        [];
      const { staves, tracks } = selectHand(partStaff, part.tracks, this.hand);
      const handLabel = staves.length < partStaff.length ? HAND_LABEL[this.hand] : null;
      const notes = expectedNotes(mei, player.timemap, staves, player.ppq, player.transpose);
      if (!notes.length)
        throw new Error(
          handLabel
            ? `A ${handLabel.toLowerCase()} não tem notas para praticar nessa parte`
            : "Essa parte não tem notas para praticar",
        );
      this.verdicts = {};
      this.counts = { hit: 0, timing: 0, wrong: 0, missed: 0 };
      this.expectedCount = notes.length;
      this.device = await practiceApi.start({
        scoreId: score.id,
        notes,
        // Without the music, every track is muted: only the cursor and the clicks remain.
        tracks: this.playAlong ? tracks : player.parts.flatMap((p) => p.tracks),
        ppq: player.ppq,
        followTempo: this.followTempo,
        waitForMe: this.waitForMe,
        countIn: this.countIn,
        instrument: `${part.name} (${instrumentName(part.program)})${handLabel ? ` · ${handLabel}` : ""}`,
        writtenBpm: player.song.bpm > 0 ? player.song.bpm : null,
        midiInput: this.midiInput,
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
    // Practice unmutes what it muted; parts muted in the mixer stay muted.
    await player.applyMutes();
    this.live = null;
  }
}

export const practice = new PracticeStore();
