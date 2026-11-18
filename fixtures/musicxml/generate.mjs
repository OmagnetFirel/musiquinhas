// Generates the public-domain MusicXML fixtures used by phase 1 tests.
// Melodies are public domain (Beethoven, traditional); arrangements are our own.
// Run: node fixtures/musicxml/generate.mjs
import { writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const DIV = 2; // divisions per quarter: eighth = 1

const TYPES = { 1: ["eighth", false], 2: ["quarter", false], 3: ["quarter", true], 4: ["half", false], 6: ["half", true], 8: ["whole", false] };

/** "E4:2" → note; "C4+E4+G4:4" → chord; "r:4" → rest */
function notes(token, { staff = 1, voice = 1 } = {}) {
  const [pitches, durStr] = token.split(":");
  const dur = Number(durStr);
  const [type, dot] = TYPES[dur];
  const tail = `<duration>${dur}</duration><voice>${voice}</voice><type>${type}</type>${dot ? "<dot/>" : ""}<staff>${staff}</staff>`;
  if (pitches === "r") return `<note><rest/>${tail}</note>`;
  return pitches
    .split("+")
    .map((p, i) => {
      const m = /^([A-G])(#|b)?(\d)$/.exec(p);
      if (!m) throw new Error(`bad pitch ${p}`);
      const alter = m[2] === "#" ? "<alter>1</alter>" : m[2] === "b" ? "<alter>-1</alter>" : "";
      return `<note>${i ? "<chord/>" : ""}<pitch><step>${m[1]}</step>${alter}<octave>${m[3]}</octave></pitch>${tail}</note>`;
    })
    .join("");
}

const bar = (s, opts) => s.trim().split(/\s+/).map((t) => notes(t, opts)).join("");
const tempo = (bpm) =>
  `<direction placement="above"><direction-type><metronome><beat-unit>quarter</beat-unit><per-minute>${bpm}</per-minute></metronome></direction-type><sound tempo="${bpm}"/></direction>`;

function scoreXml({ title, composer, parts }) {
  const partList = parts
    .map(
      (p, i) =>
        `<score-part id="P${i + 1}"><part-name>${p.name}</part-name><score-instrument id="P${i + 1}-I1"><instrument-name>${p.name}</instrument-name></score-instrument><midi-instrument id="P${i + 1}-I1"><midi-channel>${i + 1}</midi-channel><midi-program>${p.program + 1}</midi-program></midi-instrument></score-part>`,
    )
    .join("");
  const body = parts
    .map(
      (p, i) =>
        `<part id="P${i + 1}">${p.measures.map((m, j) => `<measure number="${j + 1}">${m}</measure>`).join("")}</part>`,
    )
    .join("\n");
  return `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE score-partwise PUBLIC "-//Recordare//DTD MusicXML 4.0 Partwise//EN" "http://www.musicxml.org/dtds/partwise.dtd">
<score-partwise version="4.0">
<work><work-title>${title}</work-title></work>
<identification><creator type="composer">${composer}</creator><rights>Domínio público</rights></identification>
<part-list>${partList}</part-list>
${body}
</score-partwise>
`;
}

const attrs = ({ fifths = 0, beats = 4, beatType = 4, clefs }) =>
  `<attributes><divisions>${DIV}</divisions><key><fifths>${fifths}</fifths></key><time><beats>${beats}</beats><beat-type>${beatType}</beat-type></time>${
    clefs.length > 1 ? `<staves>${clefs.length}</staves>` : ""
  }${clefs.map((c, i) => `<clef number="${i + 1}"><sign>${c === "F" ? "F" : "G"}</sign><line>${c === "F" ? 4 : 2}</line></clef>`).join("")}</attributes>`;

// ---- Ode to Joy (Beethoven, 9th symphony theme) ------------------------------------------
const ODE = [
  "E4:2 E4:2 F4:2 G4:2", "G4:2 F4:2 E4:2 D4:2", "C4:2 C4:2 D4:2 E4:2", "E4:3 D4:1 D4:4",
  "E4:2 E4:2 F4:2 G4:2", "G4:2 F4:2 E4:2 D4:2", "C4:2 C4:2 D4:2 E4:2", "D4:3 C4:1 C4:4",
  "D4:2 D4:2 E4:2 C4:2", "D4:2 E4:1 F4:1 E4:2 C4:2", "D4:2 E4:1 F4:1 E4:2 D4:2", "C4:2 D4:2 G3:4",
  "E4:2 E4:2 F4:2 G4:2", "G4:2 F4:2 E4:2 D4:2", "C4:2 C4:2 D4:2 E4:2", "D4:3 C4:1 C4:4",
];
// Harmony per bar: one or two chords (half notes when two).
const HARM = ["C", "G", "C", "G", "C", "G", "C", "G C", "G", "C", "G", "C G", "C", "G", "C", "G C"];
const RH = { C: "E4+G4", G: "D4+G4", F: "C4+F4" };
const LH_ROOT = { C: ["C3", "G2"], G: ["G2", "D3"], F: ["F2", "C3"] };

function accompaniment(h, variation) {
  const chords = h.split(" ");
  if (chords.length === 2) {
    const [a, b] = chords;
    return {
      rh: `${RH[a]}:4 ${RH[b]}:4`,
      lh: variation === 0 ? `${LH_ROOT[a][0]}:4 ${LH_ROOT[b][0]}:4` : `${LH_ROOT[a][0]}:1 ${LH_ROOT[a][1]}:1 ${LH_ROOT[a][0]}:2 ${LH_ROOT[b][0]}:1 ${LH_ROOT[b][1]}:1 ${LH_ROOT[b][0]}:2`,
    };
  }
  const [r, f] = LH_ROOT[h];
  return {
    rh: variation === 0 ? `${RH[h]}:8` : `${RH[h]}:4 ${RH[h]}:4`,
    lh: variation === 0 ? `${r}:4 ${f}:4` : `${r}:1 ${f}:1 ${r}:1 ${f}:1 ${r}:1 ${f}:1 ${r}:1 ${f}:1`,
  };
}

function odeToJoy() {
  const melody = [];
  const piano = [];
  for (let v = 0; v < 2; v++) {
    ODE.forEach((m, i) => {
      const first = v === 0 && i === 0;
      const { rh, lh } = accompaniment(HARM[i], v);
      melody.push((first ? attrs({ clefs: ["G"] }) + tempo(100) : "") + bar(v === 1 ? m.replace(/([A-G][#b]?)4(?=[:+])/g, "$15").replace(/G3(?=[:+])/g, "G4") : m));
      piano.push(
        (first ? attrs({ clefs: ["G", "F"] }) : "") +
          bar(rh, { staff: 1, voice: 1 }) +
          `<backup><duration>${4 * DIV}</duration></backup>` +
          bar(lh, { staff: 2, voice: 5 }),
      );
    });
  }
  melody[melody.length - 1] += `<barline location="right"><bar-style>light-heavy</bar-style></barline>`;
  piano[piano.length - 1] += `<barline location="right"><bar-style>light-heavy</bar-style></barline>`;
  return scoreXml({
    title: "Ode à Alegria",
    composer: "Ludwig van Beethoven (arr. Musiquinhas)",
    parts: [
      { name: "Flauta", program: 73, measures: melody },
      { name: "Piano", program: 0, measures: piano },
    ],
  });
}

// ---- Repeats with 1st/2nd endings + 3/4 (traditional "Brilha, brilha, estrelinha") -----
function twinkleRepeats() {
  const m = [
    "C4:2 C4:2 G4:2 G4:2", "A4:2 A4:2 G4:4", "F4:2 F4:2 E4:2 E4:2", "D4:2 D4:2 C4:4",
    "D4:2 D4:2 C4:4", "G4:2 G4:2 F4:2 F4:2", "E4:2 E4:2 D4:4", "C4:8",
  ];
  const measures = m.map((s, i) => {
    let pre = "";
    let post = "";
    if (i === 0) pre = attrs({ clefs: ["G"] }) + tempo(90) + `<barline location="left"><bar-style>heavy-light</bar-style><repeat direction="forward"/></barline>`;
    if (i === 3) {
      pre = `<barline location="left"><ending number="1" type="start"/></barline>`;
      post = `<barline location="right"><bar-style>light-heavy</bar-style><ending number="1" type="stop"/><repeat direction="backward"/></barline>`;
    }
    if (i === 4) {
      pre = `<barline location="left"><ending number="2" type="start"/></barline>`;
      post = `<barline location="right"><ending number="2" type="discontinue"/></barline>`;
    }
    if (i === 7) post = `<barline location="right"><bar-style>light-heavy</bar-style></barline>`;
    return pre + bar(s) + post;
  });
  return scoreXml({ title: "Brilha, brilha, estrelinha", composer: "Tradicional", parts: [{ name: "Piano", program: 0, measures }] });
}

// ---- Lead sheet: Ode to Joy melody + chord symbols (<harmony>) ----------------------------
const HARMONY_KIND = {
  C: ["C", "major"],
  G: ["G", "major"],
  G7: ["G", "dominant"],
  F: ["F", "major"],
};
function harmony(sym) {
  const [step, kind] = HARMONY_KIND[sym];
  return `<harmony><root><root-step>${step}</root-step></root><kind>${kind}</kind></harmony>`;
}
function odeLeadSheet() {
  const measures = ODE.map((m, i) => {
    const chords = HARM[i].split(" ").map((c) => (c === "G" && i % 4 === 3 ? "G7" : c));
    let body;
    if (chords.length === 2) {
      // Second chord on beat 3: split the melody at half of the bar.
      const first = [];
      const second = [];
      let acc = 0;
      for (const t of m.trim().split(/\s+/)) {
        (acc < 4 ? first : second).push(t);
        acc += Number(t.split(":")[1]);
      }
      body = harmony(chords[0]) + bar(first.join(" ")) + harmony(chords[1]) + bar(second.join(" "));
    } else {
      body = harmony(chords[0]) + bar(m);
    }
    return (i === 0 ? attrs({ clefs: ["G"] }) + tempo(100) : "") + body;
  });
  measures[measures.length - 1] += `<barline location="right"><bar-style>light-heavy</bar-style></barline>`;
  return scoreXml({
    title: "Ode à Alegria (lead sheet)",
    composer: "Ludwig van Beethoven",
    parts: [{ name: "Melodia", program: 73, measures }],
  });
}

// ---- Bella Ciao (traditional Italian, public domain): lead sheet with repeat + endings ----
// Durations in eighths (DIV = 2): 1 = eighth, 2 = quarter, 4 = half.
export const BELLA = {
  pickup: "r:1 E4:1 A4:1 B4:1",
  bars: [
    ["Am", "C5:1 A4:4 E4:1 A4:1 B4:1"],
    ["Am", "C5:1 A4:4 E4:1 A4:1 B4:1"],
    ["Am|G", "C5:2 B4:1 A4:1|C5:2 B4:1 A4:1"],
    ["F|E", "E5:2 E5:2|E5:1 E5:1 D5:1 E5:1"],
    ["Dm", "F5:1 F5:4 F5:1 E5:1 D5:1"],
    ["Am", "F5:1 E5:4 E5:1 D5:1 C5:1"],
    ["E", "B4:2 E5:2 C5:2 B4:2"],
  ],
  first: ["Am", "A4:4 r:1 E4:1 A4:1 B4:1"],
  second: ["Am", "A4:4 r:4"],
};

function bellaCiao() {
  const KIND = { Am: ["A", "minor"], G: ["G", "major"], F: ["F", "major"], E: ["E", "major"], Dm: ["D", "minor"] };
  const harm = (s) => `<harmony><root><root-step>${KIND[s][0]}</root-step></root><kind>${KIND[s][1]}</kind></harmony>`;
  const body = ([chords, notes]) => {
    const cs = chords.split("|");
    const ns = notes.split("|");
    return cs.map((c, i) => harm(c) + bar(ns[i] ?? "")).join("");
  };
  const measures = [];
  measures.push(attrs({ clefs: ["G"] }) + tempo(100) + bar(BELLA.pickup));
  BELLA.bars.forEach((b, i) => {
    const pre = i === 0 ? `<barline location="left"><bar-style>heavy-light</bar-style><repeat direction="forward"/></barline>` : "";
    measures.push(pre + body(b));
  });
  measures.push(
    `<barline location="left"><ending number="1" type="start"/></barline>` +
      body(BELLA.first) +
      `<barline location="right"><bar-style>light-heavy</bar-style><ending number="1" type="stop"/><repeat direction="backward"/></barline>`,
  );
  measures.push(
    `<barline location="left"><ending number="2" type="start"/></barline>` +
      body(BELLA.second) +
      `<barline location="right"><bar-style>light-heavy</bar-style><ending number="2" type="stop"/></barline>`,
  );
  const xml = scoreXml({ title: "Bella Ciao", composer: "Tradicional italiana", parts: [{ name: "Melodia", program: 73, measures }] });
  // The pickup bar is incomplete (2 beats): mark it implicit.
  return xml.replace('<measure number="1">', '<measure number="0" implicit="yes">');
}

writeFileSync(join(here, "bella-ciao.musicxml"), bellaCiao());
writeFileSync(join(here, "ode-to-joy.musicxml"), odeToJoy());
writeFileSync(join(here, "ode-lead-sheet.musicxml"), odeLeadSheet());
writeFileSync(join(here, "twinkle-repeats.musicxml"), twinkleRepeats());
console.log("ok");
