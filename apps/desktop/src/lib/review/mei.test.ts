import { beforeAll, describe, expect, it } from "vitest";
import { DOMParser as LDOMParser } from "linkedom";

// Node has no XML DOM; linkedom provides one with the modern APIs the editor uses.
beforeAll(() => {
  const g = globalThis as Record<string, unknown>;
  g.DOMParser ??= LDOMParser;
  g.XMLSerializer ??= class {
    serializeToString(doc: { toString(): string }) {
      return doc.toString();
    }
  };
});
import { keyAccidental, MeiDoc, parseKeySig } from "./mei";

const MEI = `<?xml version="1.0" encoding="UTF-8"?>
<mei xmlns="http://www.music-encoding.org/ns/mei">
<music><body><mdiv><score>
<scoreDef key.sig="1f"><staffGrp>
  <staffDef n="1" lines="5" clef.shape="G" clef.line="2"/>
  <staffDef n="2" lines="5" clef.shape="F" clef.line="4"/>
</staffGrp></scoreDef>
<section><measure xml:id="m1" n="1">
  <staff n="1"><layer n="1">
    <note xml:id="n1" dur="4" dur.ppq="1" oct="4" pname="b" accid.ges="f"/>
    <note xml:id="n2" dur="4" oct="4" pname="a"/>
    <rest xml:id="r1" dur="2"/>
  </layer></staff>
  <staff n="2"><layer n="1"><rest xml:id="r2" dur="1"/></layer></staff>
  <tempo xml:id="t1" staff="1" tstamp="1" midi.bpm="90" mm="90" mm.unit="4">♩ = 90</tempo>
</measure></section>
</score></mdiv></body></music></mei>`;

describe("key signatures", () => {
  it("parses and applies them", () => {
    expect(parseKeySig("2s")).toBe(2);
    expect(parseKeySig("1f")).toBe(-1);
    expect(parseKeySig("0")).toBe(0);
    expect(keyAccidental("b", -1)).toBe("f");
    expect(keyAccidental("e", -1)).toBe(null);
    expect(keyAccidental("c", 2)).toBe("s");
  });
});

describe("MeiDoc", () => {
  it("moving a note picks up the key-signature accidental", () => {
    const d = new MeiDoc(MEI);
    d.stepPitch("n2", 1); // A4 → B4 in F major sounds B♭
    const n = d.find("n2")!;
    expect(n.getAttribute("pname")).toBe("b");
    expect(n.getAttribute("accid.ges")).toBe("f");
    d.stepPitch("n2", 1); // → C5, no accidental
    expect(n.getAttribute("pname")).toBe("c");
    expect(n.getAttribute("oct")).toBe("5");
    expect(n.hasAttribute("accid.ges")).toBe(false);
  });

  it("written accidentals override the key", () => {
    const d = new MeiDoc(MEI);
    d.setAccidental("n1", "n");
    expect(d.find("n1")!.getAttribute("accid.ges")).toBe("n");
    d.setAccidental("n1", null);
    expect(d.find("n1")!.getAttribute("accid.ges")).toBe("f");
  });

  it("changes durations and drops stale ticks", () => {
    const d = new MeiDoc(MEI);
    d.setDuration("n1", "8", 1);
    const n = d.find("n1")!;
    expect(n.getAttribute("dur")).toBe("8");
    expect(n.getAttribute("dots")).toBe("1");
    expect(n.hasAttribute("dur.ppq")).toBe(false);
    expect(d.describe("n1")).toMatchObject({ kind: "note", dur: "8", dots: 1, pname: "b" });
  });

  it("deletes into a rest and inserts back, using the staff clef", () => {
    const d = new MeiDoc(MEI);
    const restId = d.deleteNote("n2")!;
    expect(d.describe(restId)).toMatchObject({ kind: "rest", dur: "4" });
    const noteId = d.insertNote("r2")!; // bass staff
    expect(d.describe(noteId)).toMatchObject({ kind: "note", pname: "d", oct: 3, dur: "1" });
  });

  it("adds chord tones a third above and deletes them", () => {
    const d = new MeiDoc(MEI);
    const added = d.insertNote("n1")!;
    const info = d.describe(added)!;
    expect(info.inChord).toBe(true);
    expect(info.pname).toBe("d");
    expect(info.oct).toBe(5);
    expect(d.describe("n1")!.dur).toBe("4"); // duration moved to the chord
    d.deleteNote(added);
    expect(d.find(added)).toBeNull();
  });

  it("reads and writes the tempo and serializes", () => {
    const d = new MeiDoc(MEI);
    expect(d.getTempo()).toBe(90);
    d.setTempo(115);
    expect(d.getTempo()).toBe(115);
    const again = new MeiDoc(d.toString());
    expect(again.getTempo()).toBe(115);
    expect(again.find("n1")).not.toBeNull();
  });
});

// OMR output of a 12/8 lead sheet: no time signature, the "8" read as a clef mark.
const LEAD = `<?xml version="1.0" encoding="UTF-8"?>
<mei xmlns="http://www.music-encoding.org/ns/mei">
<music><body><mdiv><score>
<scoreDef><staffGrp>
  <staffDef n="1" lines="5"><clef shape="G" line="2" dis="8" dis.place="below"/><keySig sig="1s"/></staffDef>
</staffGrp></scoreDef>
<section>
<measure n="1"><staff n="1"><layer n="1">
  <beam><note xml:id="a1" dur="8" oct="2" pname="b"/><note dur="8" oct="3" pname="c"/><note dur="8" oct="2" pname="b"/></beam>
  <note dur="4" dots="1" oct="3" pname="e"/><note dur="2" dots="1" oct="3" pname="g"/>
</layer></staff></measure>
<measure n="2"><staff n="1"><layer n="1">
  <note xml:id="b1" dur="2" oct="3" pname="g"/><note dur="4" oct="3" pname="f"/><note dur="2" dots="1" oct="3" pname="e"/>
</layer></staff></measure>
<measure n="3"><staff n="1"><layer n="1">
  <tuplet num="3" numbase="2"><note dur="4" oct="3" pname="e"/><note dur="4" oct="3" pname="e"/><note dur="4" oct="3" pname="e"/></tuplet>
  <mRest/>
</layer></staff></measure>
<measure n="4"><staff n="1"><layer n="1"><note dur="2" dots="1" oct="3" pname="e"/></layer></staff></measure>
</section>
</score></mdiv></body></music></mei>`;

describe("whole-score fixes", () => {
  it("sets a missed time signature and flags measures that do not add up", () => {
    const d = new MeiDoc(LEAD);
    expect(d.getMeter()).toBeNull();
    expect(d.measureIssues()).toEqual([]);
    d.setMeter(12, 8);
    const again = new MeiDoc(d.toString());
    expect(again.getMeter()).toEqual([12, 8]);
    // 1: 1½ + 1½ + 3 = 6 ✓ · 2: 2 + 1 + 3 = 6 ✓ · 3: triplet (2) + whole-measure rest = 8 ✕
    // · 4: 3 of 6 is a short last measure (pickup), not an error.
    expect(again.measureIssues().map((i) => [i.n, i.quarters])).toEqual([["3", 8]]);
    expect(again.measureIssues()[0]!.expected).toBe(6);
  });

  it("removes a stray octave mark from the clef, keeping notes on their lines", () => {
    const d = new MeiDoc(LEAD);
    expect(d.clefOctave()).toBe(-1);
    d.clearClefOctave();
    expect(d.clefOctave()).toBe(0);
    expect(d.describe("a1")?.oct).toBe(3);
    expect(d.describe("b1")?.oct).toBe(4);
  });
});
