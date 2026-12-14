import { describe, expect, it } from "vitest";
import { H, LOOP, ONE_SHOT, W, makePixels, render, type Mood } from "./art";
import { Brain, SLEEP_AFTER_MS, STREAK, type Inputs, type Tally } from "./brain";

const zero: Tally = { hit: 0, timing: 0, wrong: 0, missed: 0 };
const idle: Inputs = { playing: false, practicing: false, counts: zero, hearing: false };
const practicing = (counts: Partial<Tally>): Inputs => ({
  ...idle,
  practicing: true,
  counts: { ...zero, ...counts },
});

function runOut(b: Brain): void {
  for (let i = 0; i < 40 && b.reacting; i++) b.tick();
}

describe("mascot brain", () => {
  it("plays along while the player plays and listens while practicing", () => {
    const b = new Brain(0);
    b.update({ ...idle, playing: true }, 1);
    expect(b.mood).toBe("play");
    b.update(practicing({}), 2);
    expect(b.mood).toBe("listen");
    b.update(idle, 3);
    expect(b.mood).toBe("idle");
  });

  it("is happy on a hit, startled on a mistake, and cheers a streak", () => {
    const b = new Brain(0);
    b.update(practicing({}), 0);
    b.update(practicing({ hit: 1 }), 1);
    expect(b.mood).toBe("yay");
    b.update(practicing({ hit: 1, wrong: 1 }), 2);
    expect(b.mood).toBe("oops");
    expect(b.streak).toBe(0);
    runOut(b);
    expect(b.mood).toBe("listen");
    b.update(practicing({ hit: 1 + STREAK, wrong: 1 }), 3);
    expect(b.mood).toBe("cheer");
  });

  it("does not let a small reaction cut a mistake short", () => {
    const b = new Brain(0);
    b.update(practicing({ missed: 1 }), 1);
    b.update(practicing({ missed: 1, hit: 1 }), 2);
    expect(b.mood).toBe("oops");
  });

  it("cheers a good run when practice ends", () => {
    const b = new Brain(0);
    b.update(practicing({ hit: 9, wrong: 1 }), 1);
    runOut(b);
    b.update({ ...idle, counts: { ...zero, hit: 9, wrong: 1 } }, 2);
    expect(b.mood).toBe("cheer");
  });

  it("falls asleep when left alone and wakes up when poked", () => {
    const b = new Brain(0);
    b.update(idle, SLEEP_AFTER_MS - 1);
    expect(b.mood).toBe("idle");
    b.update(idle, SLEEP_AFTER_MS);
    expect(b.mood).toBe("sleep");
    b.poke(SLEEP_AFTER_MS + 1);
    expect(b.mood).toBe("wake");
    runOut(b);
    expect(b.mood).toBe("idle");
  });

  it("wakes up when the music starts", () => {
    const b = new Brain(0);
    b.update(idle, SLEEP_AFTER_MS);
    b.update({ ...idle, playing: true }, SLEEP_AFTER_MS + 1);
    expect(b.mood).toBe("wake");
    runOut(b);
    expect(b.mood).toBe("play");
  });

  it("treats cleared marks as a fresh start, not as a mistake", () => {
    const b = new Brain(0);
    b.update(practicing({ hit: 3 }), 1);
    runOut(b);
    b.update(practicing({}), 2);
    expect(b.mood).toBe("listen");
    expect(b.streak).toBe(0);
  });
});

describe("mascot art", () => {
  it("renders every frame of every mood inside the canvas", () => {
    const px = makePixels();
    const moods = Object.keys({ ...LOOP, ...ONE_SHOT }) as Mood[];
    for (const mood of moods) {
      const frames = LOOP[mood] ?? ONE_SHOT[mood] ?? 1;
      for (let f = 0; f < frames; f++) {
        render(px, mood, f);
        expect(px.data.length).toBe(W * H * 4);
      }
      // The scene is never blank (piano + diva cover a good part of the canvas).
      let opaque = 0;
      for (let i = 3; i < px.data.length; i += 4) if (px.data[i] === 255) opaque++;
      expect(opaque).toBeGreaterThan(W * H * 0.3);
    }
  });

  it("is deterministic", () => {
    const a = makePixels();
    const b = makePixels();
    render(a, "play", 7);
    render(b, "play", 7);
    expect(a.data).toEqual(b.data);
  });
});
