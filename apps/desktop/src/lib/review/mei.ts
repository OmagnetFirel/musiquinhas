/**
 * Minimal MEI editor for the review screen. Operates on Verovio's MEI (converted from the
 * OMR MusicXML) and keeps it playable: pitch edits recompute the key-signature accidental
 * (`accid.ges`), deletions leave a rest of the same length so measures stay full.
 */

const MEI_NS = "http://www.music-encoding.org/ns/mei";
const XML_NS = "http://www.w3.org/XML/1998/namespace";

export type Duration = "1" | "2" | "4" | "8" | "16" | "32";
export type Accidental = "s" | "f" | "n" | "ss" | "ff";

export const STEPS = ["c", "d", "e", "f", "g", "a", "b"] as const;
type Step = (typeof STEPS)[number];

const SHARP_ORDER: Step[] = ["f", "c", "g", "d", "a", "e", "b"];
const FLAT_ORDER: Step[] = ["b", "e", "a", "d", "g", "c", "f"];

export interface NoteInfo {
  id: string;
  kind: "note" | "rest";
  pname?: Step;
  oct?: number;
  dur: Duration | null;
  dots: number;
  accid: Accidental | null;
  inChord: boolean;
}

/** "2s" / "1f" / "0" → circle-of-fifths value. */
export function parseKeySig(sig: string | null): number | null {
  if (!sig) return null;
  const m = /^(\d+)([sf])?$/.exec(sig.trim());
  if (!m) return null;
  const n = Number(m[1]);
  return m[2] === "f" ? -n : n;
}

/** Accidental implied by the key signature for a step. */
export function keyAccidental(step: Step, fifths: number): "s" | "f" | null {
  if (fifths > 0 && SHARP_ORDER.slice(0, fifths).includes(step)) return "s";
  if (fifths < 0 && FLAT_ORDER.slice(0, -fifths).includes(step)) return "f";
  return null;
}

export class MeiDoc {
  readonly doc: Document;
  private ids = new Map<string, Element>();
  private counter = 0;

  constructor(xml: string) {
    this.doc = new DOMParser().parseFromString(xml, "application/xml");
    const err = this.doc.getElementsByTagName("parsererror")[0];
    if (err) throw new Error(`MEI inválido: ${err.textContent ?? ""}`);
    this.reindex();
  }

  toString(): string {
    return new XMLSerializer().serializeToString(this.doc);
  }

  private reindex(): void {
    this.ids.clear();
    for (const el of Array.from(this.doc.querySelectorAll("*"))) {
      const id = el.getAttribute("xml:id");
      if (id) this.ids.set(id, el);
    }
  }

  find(id: string): Element | null {
    return this.ids.get(id) ?? null;
  }

  private newId(prefix: string): string {
    let id: string;
    do id = `${prefix}-mq${++this.counter}`;
    while (this.ids.has(id));
    return id;
  }

  private create(name: string, id: string): Element {
    const el = this.doc.createElementNS(MEI_NS, name);
    el.setAttributeNS(XML_NS, "xml:id", id);
    this.ids.set(id, el);
    return el;
  }

  /** Element carrying the duration (the chord for chord notes). */
  private durationHolder(el: Element): Element {
    const p = el.parentElement;
    return p && p.localName === "chord" ? p : el;
  }

  describe(id: string): NoteInfo | null {
    const el = this.find(id);
    if (!el || (el.localName !== "note" && el.localName !== "rest")) return null;
    const holder = this.durationHolder(el);
    return {
      id,
      kind: el.localName as "note" | "rest",
      pname: (el.getAttribute("pname") ?? undefined) as Step | undefined,
      oct: el.hasAttribute("oct") ? Number(el.getAttribute("oct")) : undefined,
      dur: (holder.getAttribute("dur") as Duration | null) ?? null,
      dots: Number(holder.getAttribute("dots") ?? 0),
      accid: this.writtenAccid(el),
      inChord: holder !== el,
    };
  }

  private writtenAccid(note: Element): Accidental | null {
    const a =
      note.getAttribute("accid") ?? note.getElementsByTagName("accid")[0]?.getAttribute("accid");
    return (a as Accidental | null) ?? null;
  }

  /** Key signature in effect at `el` (last one before it in document order). */
  keyAt(el: Element): number {
    let fifths = 0;
    for (const node of Array.from(this.doc.querySelectorAll("*"))) {
      if (node === el) break;
      const k =
        node.localName === "keySig"
          ? parseKeySig(node.getAttribute("sig"))
          : parseKeySig(node.getAttribute("key.sig"));
      if (k !== null) fifths = k;
    }
    return fifths;
  }

  /** Re-derives the sounding accidental from the written one or the key signature. */
  private syncGestural(note: Element): void {
    const written = this.writtenAccid(note);
    if (written) {
      note.setAttribute("accid.ges", written);
      return;
    }
    const step = note.getAttribute("pname") as Step | null;
    const ges = step ? keyAccidental(step, this.keyAt(note)) : null;
    if (ges) note.setAttribute("accid.ges", ges);
    else note.removeAttribute("accid.ges");
  }

  /** Moves a note up/down by diatonic steps (keeps the key's accidental). */
  stepPitch(id: string, delta: number): void {
    const note = this.find(id);
    if (!note || note.localName !== "note") return;
    const step = (note.getAttribute("pname") ?? "c") as Step;
    const oct = Number(note.getAttribute("oct") ?? 4);
    const abs = oct * 7 + STEPS.indexOf(step) + delta;
    const clamped = Math.min(8 * 7 + 6, Math.max(0, abs));
    note.setAttribute("pname", STEPS[clamped % 7]!);
    note.setAttribute("oct", String(Math.floor(clamped / 7)));
    // A written accidental belonged to the old pitch.
    note.removeAttribute("accid");
    for (const a of Array.from(note.getElementsByTagName("accid"))) a.remove();
    this.syncGestural(note);
  }

  setAccidental(id: string, accid: Accidental | null): void {
    const note = this.find(id);
    if (!note || note.localName !== "note") return;
    for (const a of Array.from(note.getElementsByTagName("accid"))) a.remove();
    if (accid) note.setAttribute("accid", accid);
    else note.removeAttribute("accid");
    this.syncGestural(note);
  }

  setDuration(id: string, dur: Duration, dots = 0): void {
    const el = this.find(id);
    if (!el) return;
    const holder = this.durationHolder(el);
    holder.setAttribute("dur", dur);
    if (dots > 0) holder.setAttribute("dots", String(dots));
    else holder.removeAttribute("dots");
    // Ticks from the original import would contradict the new value.
    holder.removeAttribute("dur.ppq");
    for (const n of Array.from(holder.getElementsByTagName("note"))) n.removeAttribute("dur.ppq");
  }

  /** Removes a note: a chord loses one tone, a single note becomes a rest. */
  deleteNote(id: string): string | null {
    const el = this.find(id);
    if (!el || el.localName !== "note") return null;
    const holder = this.durationHolder(el);
    if (holder !== el) {
      el.remove();
      this.ids.delete(id);
      const left = holder.getElementsByTagName("note");
      return left[0]?.getAttribute("xml:id") ?? null;
    }
    const rest = this.create("rest", this.newId("rest"));
    for (const a of ["dur", "dots"]) {
      const v = el.getAttribute(a);
      if (v) rest.setAttribute(a, v);
    }
    el.replaceWith(rest);
    this.ids.delete(id);
    return rest.getAttribute("xml:id");
  }

  /**
   * Inserts a note: a rest becomes a note (middle of the staff), a note gets a chord
   * tone a third above. Returns the id of the new note.
   */
  insertNote(id: string): string | null {
    const el = this.find(id);
    if (!el) return null;
    if (el.localName === "rest") {
      const bass = this.clefShapeFor(el) === "F";
      const note = this.create("note", this.newId("note"));
      for (const a of ["dur", "dots"]) {
        const v = el.getAttribute(a);
        if (v) note.setAttribute(a, v);
      }
      note.setAttribute("pname", bass ? "d" : "b");
      note.setAttribute("oct", bass ? "3" : "4");
      el.replaceWith(note);
      this.ids.delete(id);
      this.syncGestural(note);
      return note.getAttribute("xml:id");
    }
    if (el.localName !== "note") return null;
    const parent: Element | null = el.parentElement;
    let chord: Element;
    if (parent && parent.localName === "chord") {
      chord = parent;
    } else {
      chord = this.create("chord", this.newId("chord"));
      for (const a of ["dur", "dots", "stem.dir"]) {
        const v = el.getAttribute(a);
        if (v) chord.setAttribute(a, v);
        if (a !== "stem.dir") el.removeAttribute(a);
      }
      el.removeAttribute("dur.ppq");
      el.replaceWith(chord);
      chord.appendChild(el);
    }
    const added = this.create("note", this.newId("note"));
    added.setAttribute("pname", el.getAttribute("pname") ?? "c");
    added.setAttribute("oct", el.getAttribute("oct") ?? "4");
    chord.appendChild(added);
    const newId = added.getAttribute("xml:id")!;
    this.stepPitch(newId, 2);
    return newId;
  }

  private clefShapeFor(el: Element): string | null {
    const staff = el.closest("staff");
    const n = staff?.getAttribute("n");
    let shape: string | null = null;
    for (const sd of Array.from(this.doc.getElementsByTagName("staffDef"))) {
      if (sd.getAttribute("n") !== n) continue;
      shape =
        sd.getAttribute("clef.shape") ??
        sd.getElementsByTagName("clef")[0]?.getAttribute("shape") ??
        shape;
    }
    return shape;
  }

  /** First tempo (quarter-note BPM), if any. */
  getTempo(): number | null {
    const t = this.doc.getElementsByTagName("tempo")[0];
    const bpm = t?.getAttribute("midi.bpm") ?? t?.getAttribute("mm");
    return bpm ? Number(bpm) : null;
  }

  /** Sets the opening tempo, creating a tempo mark in the first measure if needed. */
  setTempo(bpm: number): void {
    const value = String(Math.round(Math.min(400, Math.max(10, bpm))));
    let t = this.doc.getElementsByTagName("tempo")[0];
    if (!t) {
      const measure = this.doc.getElementsByTagName("measure")[0];
      if (!measure) return;
      t = this.create("tempo", this.newId("tempo"));
      t.setAttribute("tstamp", "1");
      t.setAttribute("staff", "1");
      t.setAttribute("place", "above");
      measure.appendChild(t);
    }
    t.setAttribute("midi.bpm", value);
    t.setAttribute("mm", value);
    t.setAttribute("mm.unit", "4");
    t.textContent = `♩ = ${value}`;
  }
}
