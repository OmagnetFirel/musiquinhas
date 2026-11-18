import { describe, expect, it } from "vitest";
import {
  COMPONENTS,
  LESSONS,
  parseFrontmatter,
  parseLesson,
  parseOptions,
  segments,
} from "./lesson";
import {
  CIRCLE,
  INTERVALS,
  above,
  circleFunctions,
  fnFromPt,
  functionOfRoman,
  harmonicField,
  keyTonic,
  majorScale,
  noteLabel,
  parseNote,
  prettyChord,
  progression,
} from "./music";
import { parseTimeline } from "./timeline";
import { chordSequence, melodic } from "./audio";

const n = (s: string) => parseNote(s)!;
const iv = (short: string) => INTERVALS.find((i) => i.short === short)!;

describe("music helpers", () => {
  it("parses notes in scientific pitch", () => {
    expect(n("C4").midi).toBe(60);
    expect(n("A4").midi).toBe(69);
    expect(n("F#3").midi).toBe(54);
    expect(n("Bb4").midi).toBe(70);
    expect(parseNote("H2")).toBeNull();
    expect(noteLabel(n("F#4"))).toBe("Fá♯");
    expect(noteLabel(n("Bb4"), true)).toBe("Si♭4");
  });

  it("spells intervals by letter, not by key", () => {
    expect(noteLabel(above(n("C4"), iv("3m")))).toBe("Mi♭");
    expect(noteLabel(above(n("C4"), iv("4A")))).toBe("Fá♯");
    expect(above(n("C4"), iv("8J")).midi).toBe(72);
    expect(noteLabel(above(n("A4"), iv("3M")))).toBe("Dó♯");
  });

  it("builds major scales with one letter per note", () => {
    expect(majorScale(n("G4")).map((x) => noteLabel(x))).toEqual([
      "Sol",
      "Lá",
      "Si",
      "Dó",
      "Ré",
      "Mi",
      "Fá♯",
    ]);
    expect(majorScale(n("F4")).map((x) => noteLabel(x))).toContain("Si♭");
    expect(majorScale(n("Db4")).map((x) => noteLabel(x))).toEqual([
      "Ré♭",
      "Mi♭",
      "Fá",
      "Sol♭",
      "Lá♭",
      "Si♭",
      "Dó",
    ]);
  });

  it("major harmonic field: qualities, symbols and the three functions", () => {
    const f = harmonicField(n("C4"));
    expect(f.map((d) => d.symbol)).toEqual(["C", "Dm", "Em", "F", "G", "Am", "B°"]);
    expect(f.map((d) => d.roman)).toEqual(["I", "ii", "iii", "IV", "V", "vi", "vii°"]);
    expect(f.map((d) => d.fn)).toEqual([
      "tonic",
      "subdominant",
      "tonic",
      "subdominant",
      "dominant",
      "tonic",
      "dominant",
    ]);
    expect(f[4]!.notes).toEqual([67, 71, 74]);
    const t = harmonicField(n("C4"), true);
    expect(t.map((d) => d.symbol)).toEqual(["C7M", "Dm7", "Em7", "F7M", "G7", "Am7", "Bm7(b5)"]);
    expect(t[4]!.notes).toEqual([67, 71, 74, 77]);
    expect(harmonicField(n("D4")).map((d) => d.symbol)).toEqual([
      "D",
      "Em",
      "F#m",
      "G",
      "A",
      "Bm",
      "C#°",
    ]);
  });

  it("progressions in degrees", () => {
    const p = progression(n("G4"), "I vi IV V7 xx");
    expect(p.map((d) => d.symbol)).toEqual(["G", "Em", "C", "D7"]);
    expect(p.map((d) => d.fn)).toEqual(["tonic", "tonic", "subdominant", "dominant"]);
  });

  it("circle of fifths: neighbours share I-IV-V, functions follow the key", () => {
    expect(CIRCLE).toHaveLength(12);
    const c = circleFunctions(0);
    expect(c.outer[0]).toBe("I");
    expect(c.outer[11]).toBe("IV"); // F
    expect(c.outer[1]).toBe("V"); // G
    expect(c.inner[0]).toBe("vi"); // Am
    expect(c.inner[2]).toBe("vii°"); // Bm position → B dim in C
    expect(functionOfRoman("vii°")).toBe("dominant");
    expect(functionOfRoman("ii7")).toBe("subdominant");
    expect(fnFromPt("Tônica")).toBe("tonic");
    expect(fnFromPt("nada")).toBeNull();
    expect(keyTonic("A").midi).toBe(57); // A3, kept low enough for chords
    expect(prettyChord("Bbm")).toBe("B♭m");
    expect(prettyChord("Bm7(b5)")).toBe("Bm7(b5)");
    expect(prettyChord("F#")).toBe("F♯");
  });

  it("audio scheduling helpers", () => {
    expect(melodic([60, 64], 500, 400)).toEqual([
      { startMs: 0, durMs: 400, key: 60 },
      { startMs: 500, durMs: 400, key: 64 },
    ]);
    const s = chordSequence(
      [
        [60, 64, 67],
        [65, 69, 72],
      ],
      120,
      2,
    );
    expect(s.starts).toEqual([0, 1000]);
    expect(s.notes.filter((x) => x.startMs === 1000).map((x) => x.key)).toEqual([53, 65, 69, 72]);
  });
});

describe("lesson format", () => {
  it("frontmatter with lists and quotes", () => {
    const f = parseFrontmatter('---\ntitulo: "A: B"\ntags: [a, b]\nvazio: []\n---\ntexto');
    expect(f.data).toEqual({ titulo: "A: B", tags: ["a", "b"], vazio: [] });
    expect(f.body).toBe("texto");
  });

  it("component options and segments", () => {
    expect(parseOptions(`notas="C4 E4" funcao=tonica x='y z'`)).toEqual({
      notas: "C4 E4",
      funcao: "tonica",
      x: "y z",
    });
    const segs = segments(
      "# Título\n\nTexto <b>cru</b>\n\n```teclado notas=C4\n```\n\n```js\nnot a component\n```\n",
    );
    expect(segs.map((s) => s.kind)).toEqual(["md", "component", "md"]);
    const md = segs[0]!.kind === "md" ? segs[0]!.html : "";
    expect(md).toContain("&lt;b&gt;"); // raw HTML is shown, not interpreted
    expect(segs[2]!.kind === "md" && segs[2]!.html).toContain("<code");
  });

  it("lesson id and defaults", () => {
    const l = parseLesson("x/07-nova-licao.md", "Sem frontmatter");
    expect(l.id).toBe("nova-licao");
    expect(l.nivel).toBe("iniciante");
  });

  it("timeline lines", () => {
    const p = parseTimeline(
      "1600–1750 | Barroco | Bach, Vivaldi | Ópera\nlixo\n1900-hoje | XX",
      2026,
    );
    expect(p).toEqual([
      {
        from: 1600,
        to: 1750,
        label: "1600–1750",
        name: "Barroco",
        composers: ["Bach", "Vivaldi"],
        description: "Ópera",
      },
      { from: 1900, to: 2026, label: "1900–hoje", name: "XX", composers: [], description: "" },
    ]);
  });
});

/** Lint of content/theory: what a reviewer would check by hand on a contribution. */
describe("bundled lessons", () => {
  it("are the six initial lessons, in order", () => {
    expect(LESSONS.map((l) => l.id)).toEqual([
      "notas-e-pauta",
      "figuras-ritmicas",
      "intervalos",
      "escalas-maiores",
      "campo-harmonico-maior",
      "linha-do-tempo",
    ]);
    expect(new Set(LESSONS.map((l) => l.ordem)).size).toBe(LESSONS.length);
  });

  for (const l of LESSONS) {
    it(`${l.id}: metadata, prerequisites and components are valid`, () => {
      expect(l.titulo.length).toBeGreaterThan(3);
      expect(l.resumo.length).toBeGreaterThan(20);
      expect(l.duracao).toBeGreaterThan(0);
      expect(l.tags.length).toBeGreaterThan(0);
      const ids = LESSONS.map((x) => x.id);
      for (const p of l.pre_requisitos) {
        expect(ids, `prerequisite ${p}`).toContain(p);
        expect(ids.indexOf(p), `${p} comes before`).toBeLessThan(ids.indexOf(l.id));
      }
      const comps = l.segments.filter((s) => s.kind === "component");
      expect(comps.length, "at least one interactive example").toBeGreaterThan(0);
      for (const c of comps) {
        if (c.kind !== "component") continue;
        const allowed = [...COMPONENTS[c.name]!, "legenda"];
        for (const k of Object.keys(c.props)) expect(allowed, `${c.name} option ${k}`).toContain(k);
        if (c.props.notas) {
          for (const x of c.props.notas.split(/\s+/)) expect(parseNote(x), x).not.toBeNull();
        }
        if (c.props.graus) {
          expect(progression(n("C4"), c.props.graus)).toHaveLength(
            c.props.graus.split(/\s+/).length,
          );
        }
        if (c.props.tom) expect(CIRCLE.map((k) => k.major)).toContain(c.props.tom);
        if (c.props.funcao) expect(fnFromPt(c.props.funcao)).not.toBeNull();
        if (c.props.lista) {
          for (const x of c.props.lista.split(/\s+/))
            expect(INTERVALS.map((i) => i.short)).toContain(x);
        }
        if (c.name === "pauta") expect(c.body).toMatch(/^X:\d/m);
        if (c.name === "linha-do-tempo") expect(parseTimeline(c.body).length).toBeGreaterThan(3);
      }
    });
  }

  it("the harmonic field lesson uses the three function colors", () => {
    const l = LESSONS.find((x) => x.id === "campo-harmonico-maior")!;
    const names = l.segments.flatMap((s) => (s.kind === "component" ? [s.name] : []));
    expect(names).toEqual(expect.arrayContaining(["campo-harmonico", "progressao", "teclado"]));
    const fns = new Set(
      l.segments.flatMap((s) =>
        s.kind === "component" && s.props.graus
          ? progression(keyTonic(s.props.tom ?? "C"), s.props.graus).map((d) => d.fn)
          : [],
      ),
    );
    expect(fns).toEqual(new Set(["tonic", "subdominant", "dominant"]));
  });
});
