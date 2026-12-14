/**
 * Ária, the mascot: an original chibi diva at a grand piano, hand-drawn as pixel art.
 *
 * Everything here is pure data + pure functions (no DOM), so a frame can be rendered to
 * any RGBA buffer: the component paints it on a <canvas>, tests paint it in memory.
 * Sprites are rows of palette keys; "." is transparent. The palette is art data, not UI
 * color, so it does not follow the theme tokens (see ADR 0021).
 */

export const W = 80;
export const H = 58;

const PALETTE: Record<string, string> = {
  k: "#2a1b33", // outline
  h: "#f27ea9", // hair
  H: "#c4507f",
  i: "#ffc4da",
  s: "#ffe2cf", // skin
  S: "#f2b39b",
  b: "#ff9db4", // blush
  e: "#3b2152", // eyes
  E: "#8b5cc7",
  w: "#ffffff",
  m: "#9a2f4b", // mouth
  t: "#ff7f95",
  r: "#ff4f6d", // bow / sash
  R: "#c42e4c",
  d: "#7b6cf0", // dress
  D: "#5141c2",
  l: "#b6adff",
  g: "#ffd36b", // gold
  G: "#d99a2b",
  p: "#f6eee0", // piano lacquer (cream)
  P: "#e0d0b8",
  q: "#fffcf5",
  j: "#3a3047", // black keys
  J: "#62587a",
  W: "#fbf8ff", // keys
  K: "#cfc8de",
  c: "#8fd3ff", // water (sweat, bubble)
  C: "#3f8fd9",
  z: "#7f93d6", // Z of sleep
  y: "#00000030", // floor shadow
};

type Rgba = [number, number, number, number];

function parse(hex: string): Rgba {
  const n = (i: number) => parseInt(hex.slice(i, i + 2), 16);
  return [n(1), n(3), n(5), hex.length > 7 ? n(7) : 255];
}

const RGBA: Record<string, Rgba> = Object.fromEntries(
  Object.entries(PALETTE).map(([k, v]) => [k, parse(v)]),
);

/** Mirrors left halves into full symmetric rows. */
function sym(halves: string[]): string[] {
  return halves.map((h) => h + [...h].reverse().join(""));
}

const flipRows = (rows: string[]) => rows.map((r) => [...r].reverse().join(""));

// ---- Sprites ----

const HEAD = [
  "......kkkkkk......",
  "....kkhhhhhhkk....",
  "...khhhhhhiiihk...",
  "..khhhhhhhhhiihk..",
  ".khhhhhhhhhhhhihk.",
  ".khhhhhhhhhhhhhhk.",
  "khhhhhhhhhhhhhhhhk",
  "khhHhhhHhhhhHhhhhk",
  "khHsHhHssHhHssHhhk",
  "khHssssssssssssHhk",
  "khHssssssssssssHhk",
  "khHssssssssssssHhk",
  "khhSssssssssssSHhk",
  "khhkSSssssssSSkhhk",
  ".khhkkSSSSSSkkhhk.",
  ".kHhhhkkkkkkhhhHk.",
];

const HAIR_BACK = [
  "..kk..............kk..",
  ".khhk............khhk.",
  ".khhk............khhk.",
  ".khHhk..........khHhk.",
  "khhHhk..........khHhhk",
  "khhHhk..........khHhhk",
  "khHhhk..........khhHhk",
  "khHhhhk........khhhHhk",
  "khhHhhk........khhHhhk",
  ".khHhhk........khhHhk.",
  ".khhHhk........khHhhk.",
  "khhhHk..........kHhhhk",
  "khhHhk..........khHhhk",
  "khHhk............khHhk",
  ".kkk..............kkk.",
];

const BOW = [
  ".kk.....kk.",
  "krrk...krrk",
  "krrrkkkrrrk",
  "krrRkrkRrrk",
  "krRRkkkRRrk",
  ".kk.kRk.kk.",
  "....kRk....",
];

const TORSO = sym([
  ".......ks",
  "....kkkss",
  "...klllkS",
  "..kllllkg",
  "..klllkdd",
  "...kkkddd",
  "...krrrrr",
  "...kdddRr",
  "...kddddd",
  "..kdlddDd",
]);

const ARM_KEYS = [".ksk", ".ksk", ".kSk", ".ksk", ".ksk", "kssk", "kssk", ".kk."];
const ARM_RAISED = [".kk...", "kssk..", "kssk..", ".kssk.", "..ksk.", "..kssk", "...ksk", "...ksk"];

// Eyes are placed at (4, 9) and (11, 9) inside the head; 3x3 boxes.
const EYES = {
  open: [".ew", ".ee", ".EE"],
  blink: ["...", "...", ".kk"],
  happy: ["...", ".k.", "k.k"],
  oops: ["k..", ".k.", "k.."],
  sleep: ["...", "...", "kkk"],
  wide: ["ew.", "ee.", "EE."],
} as const;
export type Eyes = keyof typeof EYES;

// Mouths are placed at (7, 12): 4 wide.
const MOUTHS = {
  smile: ["k..k", ".kk."],
  sing: ["....", ".kk.", ".mm."],
  joy: ["kkkk", "kttk", ".mm."],
  wobble: [".kk.", "k..k"],
  sleep: ["....", ".mm."],
  hum: ["....", ".kk."],
} as const;
export type Mouth = keyof typeof MOUTHS;

const NOTE = ["..xX.", "..x.X", "..x..", "xxx..", "xXx.."];
const NOTES2 = ["..xxxxx", "..x...x", "..x...x", "xxx.xxx", "xXx.xXx"];
const SPARKLE = ["..x..", "..x..", "xxwxx", "..x..", "..x.."];
const SPARK_SMALL = [".x.", "xwx", ".x."];
const HEART = [".xx.xx.", "xwxxxxx", "xxxxxxx", ".xxxxx.", "..xxx..", "...x..."];
const Z_BIG = ["xxxxx", "...x.", "..x..", ".x...", "xxxxx"];
const Z_SMALL = ["xxxx", "..x.", ".x..", "xxxx"];
const DROP = [".c.", "ccc", "cwc", ".c."];

// ---- Buffer ----

export interface Pixels {
  data: Uint8ClampedArray;
}

export function makePixels(): Pixels {
  return { data: new Uint8ClampedArray(W * H * 4) };
}

function put(px: Pixels, x: number, y: number, key: string): void {
  if (x < 0 || y < 0 || x >= W || y >= H) return;
  const c = RGBA[key];
  if (!c) return;
  const o = (y * W + x) * 4;
  const d = px.data;
  if (c[3] === 255 || d[o + 3] === 0) {
    d.set(c, o);
    return;
  }
  const a = c[3] / 255;
  for (let i = 0; i < 3; i++) d[o + i] = (d[o + i] ?? 0) * (1 - a) + (c[i] ?? 0) * a;
}

function sprite(
  px: Pixels,
  rows: readonly string[],
  x: number,
  y: number,
  map: Record<string, string> = {},
): void {
  rows.forEach((row, j) => {
    [...row].forEach((ch, i) => {
      if (ch !== ".") put(px, x + i, y + j, map[ch] ?? ch);
    });
  });
}

function erase(px: Pixels, x: number, y: number): void {
  px.data.fill(0, (y * W + x) * 4, (y * W + x) * 4 + 4);
}

function rect(px: Pixels, x0: number, y0: number, x1: number, y1: number, key: string): void {
  for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) put(px, x, y, key);
}

// ---- Piano (procedural: it is all straight lines) ----

const KEYS_X = 26;
const KEYS_N = 14;
const KEYS_Y = 37;
/** Left edge of the diva's head. */
const HX = 38;

function pianoBack(px: Pixels): void {
  // Floor shadow.
  for (let x = 6; x < 76; x++) {
    const t = (x - 41) / 35;
    const half = Math.round(2 * Math.sqrt(Math.max(0, 1 - t * t)));
    for (let y = 55 - half; y <= 55 + half; y++) put(px, x, y, "y");
  }
  // Open lid: a slanted sail behind the diva, its underside in shade, raised off the
  // case on the left so the opening shows.
  const A: Pt = [8, 31];
  const B: Pt = [43, 34];
  const C: Pt = [28, 8];
  const D: Pt = [8, 17];
  polygon(px, [A, B, C, D], "P");
  // Gold inlay just inside the two long edges, a lit rim on the right one.
  line(px, [10, 19], [27, 11], "g");
  line(px, [28, 12], [40, 32], "g");
  line(px, [29, 10], [42, 32], "q");
  // Prop stick.
  line(px, [17, 33], [17, 31], "G");
}

type Pt = readonly [number, number];

function line(px: Pixels, a: Pt, b: Pt, key: string): void {
  walk(a, b, (x, y) => put(px, x, y, key));
}

/** Bresenham: visits every pixel from `a` to `b`, both ends included. */
function walk([x0, y0]: Pt, [x1, y1]: Pt, visit: (x: number, y: number) => void): void {
  const dx = Math.abs(x1 - x0);
  const dy = -Math.abs(y1 - y0);
  const sx = x0 < x1 ? 1 : -1;
  const sy = y0 < y1 ? 1 : -1;
  let err = dx + dy;
  let x = x0;
  let y = y0;
  for (;;) {
    visit(x, y);
    if (x === x1 && y === y1) return;
    const e2 = 2 * err;
    if (e2 >= dy) {
      err += dy;
      x += sx;
    }
    if (e2 <= dx) {
      err += dx;
      y += sy;
    }
  }
}

/** Fills a convex polygon between its outline pixels, then outlines it. */
function polygon(px: Pixels, pts: Pt[], key: string): void {
  const span = new Map<number, [number, number]>();
  const mark = (x: number, y: number) => {
    const s = span.get(y);
    span.set(y, s ? [Math.min(s[0], x), Math.max(s[1], x)] : [x, x]);
  };
  pts.forEach((p, i) => walk(p, pts[(i + 1) % pts.length] ?? p, mark));
  for (const [y, [a, b]] of span) for (let x = a; x <= b; x++) put(px, x, y, key);
  pts.forEach((p, i) => line(px, p, pts[(i + 1) % pts.length] ?? p, "k"));
}

function pianoFront(px: Pixels, pressed: ReadonlySet<number>): void {
  const x0 = 8;
  const x1 = 71;
  // Back leg first: it stands behind the case.
  leg(px, 11, 6, "P");
  // Case.
  rect(px, x0, 34, x1, 46, "p");
  for (let x = x0; x <= x1; x++) {
    put(px, x, 34, "k");
    put(px, x, 35, "q");
    put(px, x, 43, "g");
    put(px, x, 45, "P");
    put(px, x, 46, "k");
  }
  for (let y = 34; y <= 46; y++) {
    put(px, x0, y, "k");
    put(px, x1, y, "k");
  }
  // Rounded bentside end.
  erase(px, x0, 34);
  put(px, x0 + 1, 35, "k");
  erase(px, x0, 46);
  put(px, x0 + 1, 45, "k");
  // Little gold medallion on the side.
  sprite(px, [".gg.", "gGGg", ".gg."], 14, 38);
  // Keyboard well: white keys 2 px with a light seam, black keys 2 px over the seams.
  rect(px, KEYS_X - 2, KEYS_Y - 1, KEYS_X + KEYS_N * 3, KEYS_Y + 5, "k");
  for (let i = 0; i < KEYS_N; i++) {
    const kx = KEYS_X + i * 3;
    const down = pressed.has(i);
    rect(px, kx, KEYS_Y, kx + 1, KEYS_Y + 4, down ? "K" : "W");
    if (!down) rect(px, kx, KEYS_Y + 4, kx + 1, KEYS_Y + 4, "K");
    else rect(px, kx, KEYS_Y, kx + 1, KEYS_Y, "k");
    if (i < KEYS_N - 1) rect(px, kx + 2, KEYS_Y, kx + 2, KEYS_Y + 4, "K");
  }
  for (let i = 0; i < KEYS_N - 1; i++) {
    if (![0, 1, 3, 4, 5].includes(i % 7)) continue;
    const bx = KEYS_X + i * 3 + 2;
    rect(px, bx, KEYS_Y, bx + 1, KEYS_Y + 2, "j");
    put(px, bx, KEYS_Y, "J");
  }
  // Front legs and the pedal lyre.
  leg(px, 18, 8, "p");
  leg(px, 63, 8, "p");
  rect(px, 40, 47, 43, 51, "k");
  rect(px, 41, 47, 42, 50, "P");
  rect(px, 38, 52, 45, 52, "g");
  put(px, 38, 52, "G");
  put(px, 45, 52, "G");
}

function leg(px: Pixels, x: number, len: number, key: string): void {
  rect(px, x, 47, x + 3, 46 + len, key);
  for (let y = 47; y <= 46 + len; y++) {
    put(px, x, y, "k");
    put(px, x + 3, y, "k");
  }
  put(px, x + 1, 47, "q");
  rect(px, x, 47 + len, x + 3, 47 + len, "G");
  rect(px, x + 1, 47 + len, x + 2, 47 + len, "g");
}

// ---- Poses ----

export type Mood = "idle" | "play" | "listen" | "sleep" | "cheer" | "yay" | "oops" | "wake";

/** Length in frames of the one-shot reactions; the loops have no end. */
export const ONE_SHOT: Partial<Record<Mood, number>> = { cheer: 16, yay: 6, oops: 14, wake: 8 };
/** Loop length in frames. */
export const LOOP: Partial<Record<Mood, number>> = { idle: 64, play: 32, listen: 32, sleep: 48 };

interface Pose {
  dx: number;
  dy: number;
  headDx: number;
  headDy: number;
  eyes: Eyes;
  mouth: Mouth;
  arms: "keys" | "raised";
  leftUp: boolean;
  rightUp: boolean;
  blush: boolean;
}

function pose(mood: Mood, f: number): Pose {
  const p: Pose = {
    dx: 0,
    dy: 0,
    headDx: 0,
    headDy: 0,
    eyes: "open",
    mouth: "smile",
    arms: "keys",
    leftUp: true,
    rightUp: true,
    blush: true,
  };
  switch (mood) {
    case "idle": {
      p.headDy = f % 32 < 16 ? 0 : 1;
      if (f === 40 || f === 41 || f === 58) p.eyes = "blink";
      if (f >= 20 && f < 32) {
        p.mouth = "hum";
        p.headDx = f < 26 ? -1 : 0;
      }
      break;
    }
    case "play": {
      const beat = Math.floor(f / 2);
      p.headDy = beat % 2;
      p.headDx = Math.floor(f / 8) % 2 ? 1 : 0;
      p.leftUp = beat % 2 === 1;
      p.rightUp = beat % 3 === 0;
      p.mouth = beat % 4 < 2 ? "sing" : "smile";
      if (f === 13) p.eyes = "blink";
      if (beat % 8 >= 6) p.eyes = "happy";
      break;
    }
    case "listen": {
      p.headDx = [0, -1, -1, 0, 1, 1][Math.floor(f / 4) % 6] ?? 0;
      p.headDy = Math.floor(f / 4) % 2;
      p.mouth = "hum";
      if (f === 22) p.eyes = "blink";
      break;
    }
    case "sleep": {
      p.dy = f % 24 < 12 ? 1 : 2;
      p.headDy = 1;
      p.eyes = "sleep";
      p.mouth = "sleep";
      break;
    }
    case "cheer": {
      p.dy = [0, -2, -4, -5, -4, -2, 0, 0, -2, -3, -2, 0, 0, 0, 0, 0][f] ?? 0;
      p.arms = "raised";
      p.eyes = "happy";
      p.mouth = "joy";
      break;
    }
    case "yay": {
      p.dy = [0, -1, -2, -1, 0, 0][f] ?? 0;
      p.eyes = "happy";
      p.mouth = "sing";
      break;
    }
    case "oops": {
      p.dx = f < 6 ? (f % 2 ? 1 : -1) : 0;
      p.headDy = f < 4 ? 0 : 1;
      p.eyes = f < 10 ? "oops" : "open";
      p.mouth = "wobble";
      p.blush = false;
      break;
    }
    case "wake": {
      p.dy = f < 3 ? -2 : 0;
      p.eyes = f < 5 ? "wide" : "open";
      p.mouth = f < 5 ? "sing" : "smile";
      break;
    }
  }
  return p;
}

const NOTE_COLORS = [
  { x: "h", X: "H" },
  { x: "d", X: "D" },
  { x: "g", X: "G" },
];

/** Deterministic 0..1 noise from an integer. */
function hash(n: number): number {
  const s = Math.sin(n * 127.1 + 311.7) * 43758.5453;
  return s - Math.floor(s);
}

function floatingNotes(px: Pixels, f: number, every: number, life: number, x0: number): void {
  for (let born = f - (f % every); born > f - life; born -= every) {
    if (born < 0) break;
    const age = f - born;
    const r = hash(born);
    const side = r < 0.5 ? x0 + Math.round(r * 30) : 60 + Math.round((r - 0.5) * 22);
    const x = side + Math.round(Math.sin((age + r * 6) / 2.2) * 2);
    const y = 26 - age * 2;
    const colors = NOTE_COLORS[Math.floor(r * 3)] ?? NOTE_COLORS[0];
    sprite(px, r > 0.5 ? NOTE : NOTES2, x, y, colors);
  }
}

/** White keys under a hand whose sprite starts at `x`. */
function keysUnder(x: number): number[] {
  return [x + 1, x + 2].map((k) => Math.floor((k - KEYS_X) / 3));
}

/** Renders one frame of `mood` into a fresh buffer (fully overwritten). */
export function render(px: Pixels, mood: Mood, frame: number): void {
  px.data.fill(0);
  const f = frame;
  const p = pose(mood, f);
  const hx = HX + p.dx;
  const hy = 10 + p.dy;

  pianoBack(px);

  // Diva, back to front.
  sprite(px, HAIR_BACK, hx - 2, hy + 5 + p.headDy);
  sprite(px, TORSO, hx, hy + 16);
  const headX = hx + p.headDx;
  const headY = hy + p.headDy;
  sprite(px, HEAD, headX, headY);
  sprite(px, BOW, headX + 9, headY - 4);
  if (p.blush) {
    put(px, headX + 4, headY + 12, "b");
    put(px, headX + 5, headY + 12, "b");
    put(px, headX + 12, headY + 12, "b");
    put(px, headX + 13, headY + 12, "b");
  }
  const eyes = EYES[p.eyes];
  sprite(px, eyes, headX + 4, headY + 9);
  sprite(px, p.eyes === "oops" ? flipRows([...eyes]) : eyes, headX + 11, headY + 9);
  sprite(px, MOUTHS[p.mouth], headX + 7, headY + 12);

  const pressed = new Set<number>();
  if (p.arms === "keys") {
    if (!p.leftUp) keysUnder(hx + 1).forEach((k) => pressed.add(k));
    if (!p.rightUp) keysUnder(hx + 13).forEach((k) => pressed.add(k));
  }
  pianoFront(px, pressed);

  if (p.arms === "keys") {
    sprite(px, ARM_KEYS, hx + 1, hy + 20 - (p.leftUp ? 1 : 0) - p.dy);
    sprite(px, flipRows(ARM_KEYS), hx + 13, hy + 20 - (p.rightUp ? 1 : 0) - p.dy);
  } else {
    sprite(px, ARM_RAISED, hx - 3, hy + 11);
    sprite(px, flipRows(ARM_RAISED), hx + 15, hy + 11);
  }

  // Effects.
  switch (mood) {
    case "play":
      floatingNotes(px, f, 5, 12, 12);
      break;
    case "listen":
      floatingNotes(px, f, 10, 12, 12);
      break;
    case "idle":
      if (f >= 20 && f < 34) floatingNotes(px, f - 20, 100, 14, 12);
      break;
    case "sleep": {
      const zs: [number, readonly string[]][] = [
        [0, Z_SMALL],
        [16, Z_BIG],
        [32, Z_SMALL],
      ];
      for (const [start, z] of zs) {
        const age = (f - start + 48) % 48;
        if (age > 30) continue;
        sprite(px, z, hx + 20 + Math.round(age / 5), hy + 8 - Math.round(age / 3), { x: "z" });
      }
      // Nose bubble, growing and popping with the breath.
      const r = [0, 1, 1, 1, 2, 2, 2, 0][Math.floor(f / 3) % 8] ?? 0;
      const bx = hx + 11 + r;
      const by = hy + p.headDy + 14;
      for (let a = 0; a < 24 && r > 0; a++) {
        const t = (a / 24) * Math.PI * 2;
        put(px, bx + Math.round(Math.cos(t) * r), by + Math.round(Math.sin(t) * r), "c");
      }
      if (r > 1) put(px, bx - 1, by - 1, "w");
      break;
    }
    case "cheer": {
      const spots: [number, number][] = [
        [hx - 8, hy + 2],
        [hx + 24, hy + 4],
        [hx - 4, hy - 6],
        [hx + 20, hy - 6],
      ];
      spots.forEach(([x, y], i) => {
        if ((f + i) % 4 < 2) sprite(px, SPARKLE, x, y, { x: "g" });
        else sprite(px, SPARK_SMALL, x + 1, y + 1, { x: "g" });
      });
      if (f >= 4) sprite(px, HEART, hx + 23, hy + 8 - Math.floor((f - 4) / 2), { x: "r" });
      break;
    }
    case "yay":
      sprite(px, f % 2 ? SPARK_SMALL : SPARKLE, hx + 21, hy + 1, { x: "g" });
      break;
    case "oops":
      sprite(px, DROP, hx + 17, hy + 4 + Math.floor(f / 3));
      break;
    case "wake":
      if (f < 6) {
        rect(px, hx + 22, hy - 2, hx + 23, hy + 4, "r");
        rect(px, hx + 22, hy + 6, hx + 23, hy + 7, "r");
      }
      break;
  }
}
