/**
 * What Ária is doing: a small state machine fed with the player/practice state.
 * Loops (idle, play, listen, sleep) follow the app; one-shot reactions (cheer, yay,
 * oops, wake) play once on top and then hand back to the loop.
 */
import { LOOP, ONE_SHOT, type Mood } from "./art";

export interface Tally {
  hit: number;
  timing: number;
  wrong: number;
  missed: number;
}

export interface Inputs {
  playing: boolean;
  practicing: boolean;
  counts: Tally;
  /** A note is sounding at the practice input right now. */
  hearing: boolean;
}

/** Idle this long and she falls asleep. */
export const SLEEP_AFTER_MS = 2 * 60_000;
/** Every this many hits in a row earns a full cheer. */
export const STREAK = 8;
/** Accuracy at the end of a practice run that earns a cheer. */
export const GOOD_RUN = 0.8;

const PRIORITY: Partial<Record<Mood, number>> = { yay: 1, wake: 2, cheer: 3, oops: 4 };

export class Brain {
  mood: Mood = "idle";
  frame = 0;
  streak = 0;
  private loop: Mood = "idle";
  private lastActive: number;
  private prev: Tally = { hit: 0, timing: 0, wrong: 0, missed: 0 };
  private wasPracticing = false;

  constructor(now: number) {
    this.lastActive = now;
  }

  /** Feeds the latest app state; returns true when the mood changed. */
  update(i: Inputs, now: number): boolean {
    const before = this.mood;
    const { hit, timing, wrong, missed } = i.counts;
    const p = this.prev;
    const reset = hit < p.hit || timing < p.timing || wrong < p.wrong || missed < p.missed;
    if (reset) this.streak = 0;
    else {
      const hits = hit - p.hit;
      const misses = wrong - p.wrong + (missed - p.missed);
      if (hits || misses || timing !== p.timing) this.lastActive = now;
      if (misses > 0) {
        this.streak = 0;
        this.react("oops");
      } else if (hits > 0) {
        const crossed =
          Math.floor((this.streak + hits) / STREAK) > Math.floor(this.streak / STREAK);
        this.streak += hits;
        this.react(crossed ? "cheer" : "yay");
      }
    }
    this.prev = { hit, timing, wrong, missed };

    if (this.wasPracticing && !i.practicing) {
      const total = hit + timing + wrong + missed;
      if (total > 0 && hit / total >= GOOD_RUN) this.react("cheer");
    }
    this.wasPracticing = i.practicing;

    if (i.playing || i.practicing || i.hearing) this.lastActive = now;
    const loop: Mood = i.playing
      ? "play"
      : i.practicing
        ? "listen"
        : now - this.lastActive >= SLEEP_AFTER_MS
          ? "sleep"
          : "idle";
    if (this.loop === "sleep" && loop !== "sleep") this.react("wake");
    this.setLoop(loop);
    return this.mood !== before;
  }

  /** The user clicked her: wake up, or a little "hi". */
  poke(now: number): void {
    this.lastActive = now;
    if (this.loop === "sleep") {
      this.setLoop("idle");
      this.react("wake");
    } else this.react("yay");
  }

  /** Advances one animation frame. */
  tick(): void {
    this.frame++;
    const len = ONE_SHOT[this.mood];
    if (len !== undefined) {
      if (this.frame >= len) this.show(this.loop);
    } else this.frame %= LOOP[this.mood] ?? 1;
  }

  /** True while a one-shot reaction is on screen. */
  get reacting(): boolean {
    return ONE_SHOT[this.mood] !== undefined;
  }

  private react(m: Mood): void {
    const current = this.reacting ? (PRIORITY[this.mood] ?? 0) : 0;
    // A reaction of the same kind already playing just carries on.
    if (m === this.mood || (PRIORITY[m] ?? 0) < current) return;
    this.show(m);
  }

  private setLoop(m: Mood): void {
    if (m === this.loop) return;
    this.loop = m;
    if (!this.reacting) this.show(m);
  }

  private show(m: Mood): void {
    this.mood = m;
    this.frame = 0;
  }
}
