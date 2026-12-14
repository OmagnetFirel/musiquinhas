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

/** A measure whose notes do not add up to the time signature. */
export interface MeasureIssue {
  /** Measure number as engraved. */
  n: string;
  /** First note or rest, to jump to it. */
  firstId: string | null;
  /** Length found and length expected, in quarter notes. */
  quarters: number;
  expected: number;
}

const DUR_QUARTERS: Record<string, number> = {
  long: 16,
  breve: 8,
  "1": 4,
  "2": 2,
  "4": 1,
  "8": 0.5,
  "16": 0.25,
  "32": 0.125,
  "64": 0.0625,
};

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

  /** The opening scoreDef and its staff definitions. */
  private openingDefs(): { scoreDef: Element | null; staffDefs: Element[] } {
    const scoreDef = this.doc.getElementsByTagName("scoreDef")[0] ?? null;
    return {
      scoreDef,
      staffDefs: scoreDef ? Array.from(scoreDef.getElementsByTagName("staffDef")) : [],
    };
  }

  /** Opening time signature as [count, unit], if any. */
  getMeter(): [number, number] | null {
    const { scoreDef, staffDefs } = this.openingDefs();
    for (const el of [scoreDef, ...staffDefs]) {
      if (!el) continue;
      const sig = el.getElementsByTagName("meterSig")[0];
      const count = sig?.getAttribute("count") ?? el.getAttribute("meter.count");
      const unit = sig?.getAttribute("unit") ?? el.getAttribute("meter.unit");
      if (count && unit && Number(count) > 0 && Number(unit) > 0)
        return [Number(count), Number(unit)];
    }
    return null;
  }

  /** Sets the opening time signature (OMR often misses it, compound meters above all). */
  setMeter(count: number, unit: number): void {
    const { scoreDef, staffDefs } = this.openingDefs();
    for (const el of [scoreDef, ...staffDefs]) {
      if (!el) continue;
      for (const a of ["meter.count", "meter.unit", "meter.sym"]) el.removeAttribute(a);
      for (const old of Array.from(el.children))
        if (old.localName === "meterSig" || old.localName === "meterSigGrp") old.remove();
    }
    for (const sd of staffDefs) {
      const sig = this.create("meterSig", this.newId("meterSig"));
      sig.setAttribute("count", String(count));
      sig.setAttribute("unit", String(unit));
      // Schema order inside staffDef: clef, keySig, meterSig.
      const after = Array.from(sd.children).filter(
        (c) => c.localName === "clef" || c.localName === "keySig",
      );
      const anchor = after[after.length - 1];
      if (anchor) anchor.after(sig);
      else sd.prepend(sig);
    }
  }

  /** Octave mark of the opening clefs: -1 (8 below), 1 (8 above) or 0. */
  clefOctave(): number {
    for (const sd of this.openingDefs().staffDefs) {
      const clef = sd.getElementsByTagName("clef")[0];
      const dis = clef?.getAttribute("dis") ?? sd.getAttribute("clef.dis");
      const place = clef?.getAttribute("dis.place") ?? sd.getAttribute("clef.dis.place");
      if (dis === "8") return place === "above" ? 1 : -1;
    }
    return 0;
  }

  /**
   * Removes an octave mark from the opening clefs (OMR reads the "8" of a missed x/8
   * time signature as one). The notes keep their place on the staff, so they move by an
   * octave.
   */
  clearClefOctave(): void {
    for (const sd of this.openingDefs().staffDefs) {
      const clef = sd.getElementsByTagName("clef")[0];
      const holder = clef?.hasAttribute("dis") ? clef : sd;
      const prefix = holder === clef ? "" : "clef.";
      if (holder.getAttribute(`${prefix}dis`) !== "8") continue;
      const shift = holder.getAttribute(`${prefix}dis.place`) === "above" ? -1 : 1;
      holder.removeAttribute(`${prefix}dis`);
      holder.removeAttribute(`${prefix}dis.place`);
      const n = sd.getAttribute("n");
      for (const staff of Array.from(this.doc.getElementsByTagName("staff"))) {
        if (staff.getAttribute("n") !== n) continue;
        for (const note of Array.from(staff.getElementsByTagName("note"))) {
          const oct = note.getAttribute("oct");
          if (oct !== null) note.setAttribute("oct", String(Number(oct) + shift));
          const ges = note.getAttribute("oct.ges");
          if (ges !== null) note.setAttribute("oct.ges", String(Number(ges) + shift));
        }
      }
    }
  }

  /** Length of a layer's content in quarter notes. */
  private span(el: Element, full: number, factor = 1): number {
    let total = 0;
    for (const c of Array.from(el.children)) {
      switch (c.localName) {
        case "note":
        case "rest":
        case "chord":
        case "space": {
          if (c.hasAttribute("grace")) break;
          const q = DUR_QUARTERS[c.getAttribute("dur") ?? ""] ?? 0;
          const dots = Number(c.getAttribute("dots") ?? 0);
          total += q * (2 - 0.5 ** dots) * factor;
          break;
        }
        case "mRest":
        case "mSpace":
        case "multiRest":
          total += full;
          break;
        case "tuplet": {
          const num = Number(c.getAttribute("num") ?? 1);
          const base = Number(c.getAttribute("numbase") ?? 1);
          total += this.span(c, full, (factor * base) / (num || 1));
          break;
        }
        case "beam":
        case "ftrem":
        case "btrem":
          total += this.span(c, full, factor);
          break;
        default:
          break;
      }
    }
    return total;
  }

  /**
   * Measures whose notes do not add up to the time signature: the usual trace of an OMR
   * rhythm mistake (a missed dot or flag). A short first or last measure is a pickup.
   */
  measureIssues(): MeasureIssue[] {
    const meter = this.getMeter();
    if (!meter) return [];
    const expected = (meter[0] * 4) / meter[1];
    const measures = Array.from(this.doc.getElementsByTagName("measure"));
    const out: MeasureIssue[] = [];
    measures.forEach((m, i) => {
      let quarters = 0;
      for (const layer of Array.from(m.getElementsByTagName("layer")))
        quarters = Math.max(quarters, this.span(layer, expected));
      if (Math.abs(quarters - expected) < 1e-6) return;
      const edge = i === 0 || i === measures.length - 1;
      if (edge && quarters < expected) return;
      const first = m.querySelector("note, rest");
      out.push({
        n: m.getAttribute("n") ?? String(i + 1),
        firstId: first?.getAttribute("xml:id") ?? null,
        quarters,
        expected,
      });
    });
    return out;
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
