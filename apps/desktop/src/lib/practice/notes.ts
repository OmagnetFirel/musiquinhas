/**
 * Expected notes for practice: the notes of one part, with MIDI pitch and engine tick,
 * read from Verovio's MEI (staves, pitches) and timemap (onset positions, repeats expanded).
 */
import type { RawTimemapEntry } from "../verovio/timemap";

const PC: Record<string, number> = { c: 0, d: 2, e: 4, f: 5, g: 7, a: 9, b: 11 };
const ACC: Record<string, number> = { s: 1, f: -1, ss: 2, ff: -2, x: 2, n: 0 };

/** Verovio suffixes notes of expanded repeats with `-rend2`, `-rend3`…; the element is the same. */
export function baseId(id: string): string {
  return id.replace(/-rend\d+$/, "");
}

export interface ExpectedNote {
  tick: number;
  pitch: number;
  id: string;
  /** Written measure number (`@n` when numeric, else its position), for metrics. */
  measure: number;
}

export interface PartStaves {
  name: string;
  staves: string[];
}

/** Part names (as engine tracks are named) with the staff numbers that belong to them. */
export function partStaves(doc: Document): PartStaves[] {
  const out: PartStaves[] = [];
  const add = (name: string, n: string) => {
    const p = out.find((x) => x.name === name);
    if (p) {
      if (!p.staves.includes(n)) p.staves.push(n);
    } else out.push({ name, staves: [n] });
  };
  for (const sd of Array.from(doc.querySelectorAll("staffDef"))) {
    const n = sd.getAttribute("n");
    if (!n) continue;
    const own = Array.from(sd.children).find((c) => c.localName === "label");
    const grp = sd.parentElement?.localName === "staffGrp" ? sd.parentElement : null;
    const grpLabel = grp
      ? Array.from(grp.children).find((c) => c.localName === "label")
      : undefined;
    const name = (grpLabel?.textContent || own?.textContent || `Pauta ${n}`).trim();
    add(name, n);
  }
  return out;
}

function midiOf(note: Element): number | null {
  const pname = note.getAttribute("pname");
  const oct = note.getAttribute("oct");
  if (!pname || oct === null) return null;
  const acc =
    note.getAttribute("accid.ges") ??
    note.getAttribute("accid") ??
    Array.from(note.children)
      .find((c) => c.localName === "accid")
      ?.getAttribute("accid.ges") ??
    Array.from(note.children)
      .find((c) => c.localName === "accid")
      ?.getAttribute("accid") ??
    null;
  return (Number(oct) + 1) * 12 + PC[pname]! + (acc ? (ACC[acc] ?? 0) : 0);
}

/**
 * Notes of the chosen staves in playing order. Tied continuations are skipped (no new
 * attack). `transpose` follows the player's transposition (the musician plays along).
 */
export function expectedNotes(
  mei: string,
  timemap: RawTimemapEntry[],
  staves: string[],
  ppq: number,
  transpose = 0,
): ExpectedNote[] {
  const doc = new DOMParser().parseFromString(mei, "application/xml");
  const byId = new Map<string, Element>();
  for (const el of Array.from(doc.querySelectorAll("note"))) {
    const id = el.getAttribute("xml:id");
    if (id) byId.set(id, el);
  }
  // Notes that continue a tie are not re-attacked.
  const tiedEnds = new Set<string>();
  for (const t of Array.from(doc.querySelectorAll("tie"))) {
    const end = t.getAttribute("endid")?.replace(/^#/, "");
    if (end) tiedEnds.add(end);
  }
  for (const n of byId.values()) {
    const tie = n.getAttribute("tie");
    if (tie === "m" || tie === "t") tiedEnds.add(n.getAttribute("xml:id") ?? "");
  }

  const measureNo = new Map<Element, number>();
  Array.from(doc.querySelectorAll("measure")).forEach((m, i) => {
    const n = Number.parseInt(m.getAttribute("n") ?? "", 10);
    measureNo.set(m, Number.isFinite(n) && n >= 0 ? n : i + 1);
  });

  const out: ExpectedNote[] = [];
  for (const e of timemap) {
    if (typeof e.qstamp !== "number" || !e.on) continue;
    for (const id of e.on) {
      const base = baseId(id);
      const el = byId.get(base);
      if (!el || tiedEnds.has(base)) continue;
      const staff = el.closest("staff")?.getAttribute("n");
      if (!staff || !staves.includes(staff)) continue;
      const pitch = midiOf(el);
      if (pitch === null) continue;
      const m = el.closest("measure");
      out.push({
        tick: Math.round(e.qstamp * ppq),
        pitch: pitch + transpose,
        id,
        measure: (m && measureNo.get(m)) ?? 0,
      });
    }
  }
  return out;
}
