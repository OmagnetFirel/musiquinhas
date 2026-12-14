/**
 * Review screen state: the OMR result as editable MEI, the original PDF page(s), the
 * current selection and an undo stack.
 */
import { api, type ScoreDetail } from "./ipc";
import { MeiDoc, type MeasureIssue, type NoteInfo } from "./review/mei";
import { renderScore, toMei } from "./verovio/client";

const UNDO_LIMIT = 100;

class ReviewStore {
  score = $state<ScoreDetail | null>(null);
  pages = $state<string[]>([]);
  originals = $state<string[]>([]);
  rendering = $state(false);
  error = $state<string | null>(null);

  selected = $state<string | null>(null);
  info = $state<NoteInfo | null>(null);
  tempo = $state<number | null>(null);
  meter = $state<[number, number] | null>(null);
  clefOctave = $state(0);
  issues = $state<MeasureIssue[]>([]);
  title = $state("");
  dirty = $state(false);
  saving = $state(false);
  canUndo = $state(false);

  private doc: MeiDoc | null = null;
  private undo: string[] = [];
  private pageWidth = 0;

  async open(id: string): Promise<void> {
    this.error = null;
    this.selected = null;
    this.info = null;
    this.pages = [];
    this.originals = [];
    this.undo = [];
    this.canUndo = false;
    this.dirty = false;
    try {
      await this.openDetail(await api.getScore(id));
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    }
  }

  /** Opens an already-fetched score (also used by the dev hook in a plain browser). */
  async openDetail(score: ScoreDetail): Promise<void> {
    try {
      this.score = score;
      this.title = score.title;
      const mei = score.mei ?? (await toMei(score.musicxml));
      this.doc = new MeiDoc(mei);
      this.tempo = this.doc.getTempo();
      this.analyze();
      void this.loadOriginals(score);
      if (this.pageWidth) await this.render(this.pageWidth);
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    }
  }

  private async loadOriginals(score: ScoreDetail): Promise<void> {
    const o = score.origin;
    if (!o) return;
    const pages = o.page !== null ? [o.page] : Array.from({ length: o.page_count }, (_, i) => i);
    const urls: string[] = [];
    for (const p of pages.slice(0, 12)) {
      urls.push(await api.scoreOriginalImage(score.id, p, 1000));
      this.originals = [...urls];
    }
  }

  async render(pageWidth: number): Promise<void> {
    this.pageWidth = pageWidth;
    if (!this.doc) return;
    this.rendering = true;
    try {
      const r = await renderScore(
        { data: this.doc.toString(), pageWidth, scale: 40, transpose: 0, withMidi: false },
        { onLayout: (n) => (this.pages = new Array<string>(n).fill("")) },
        "review",
      );
      this.pages = r.pages;
      this.error = null;
    } catch (e) {
      if (e instanceof DOMException && e.name === "AbortError") return;
      this.error = e instanceof Error ? e.message : String(e);
    } finally {
      this.rendering = false;
    }
  }

  /** Meter, clef and measure lengths, refreshed after every edit. */
  private analyze(): void {
    if (!this.doc) return;
    this.meter = this.doc.getMeter();
    this.clefOctave = this.doc.clefOctave();
    this.issues = this.doc.measureIssues();
  }

  setMeter(count: number, unit: number): Promise<void> {
    return this.edit((d) => d.setMeter(count, unit));
  }
  clearClefOctave(): Promise<void> {
    return this.edit((d) => d.clearClefOctave());
  }

  select(id: string | null): void {
    this.selected = id;
    this.info = id && this.doc ? this.doc.describe(id) : null;
  }

  /** Applies an edit, records undo, re-renders and keeps (or moves) the selection. */
  private async edit(fn: (d: MeiDoc) => string | null | void): Promise<void> {
    if (!this.doc) return;
    this.undo.push(this.doc.toString());
    if (this.undo.length > UNDO_LIMIT) this.undo.shift();
    this.canUndo = true;
    const next = fn(this.doc);
    const keep = typeof next === "string" ? next : this.selected;
    // Re-parse so ids stay consistent with what Verovio will render.
    this.doc = new MeiDoc(this.doc.toString());
    this.analyze();
    this.dirty = true;
    this.select(keep);
    await this.render(this.pageWidth);
  }

  async undoLast(): Promise<void> {
    const prev = this.undo.pop();
    if (!prev) return;
    this.canUndo = this.undo.length > 0;
    this.doc = new MeiDoc(prev);
    this.tempo = this.doc.getTempo();
    this.analyze();
    this.dirty = true;
    this.select(this.selected && this.doc.find(this.selected) ? this.selected : null);
    await this.render(this.pageWidth);
  }

  stepPitch(delta: number): Promise<void> {
    const id = this.selected;
    return id ? this.edit((d) => d.stepPitch(id, delta)) : Promise.resolve();
  }
  setDuration(dur: NoteInfo["dur"] & string, dots = 0): Promise<void> {
    const id = this.selected;
    return id ? this.edit((d) => d.setDuration(id, dur, dots)) : Promise.resolve();
  }
  setAccidental(a: Parameters<MeiDoc["setAccidental"]>[1]): Promise<void> {
    const id = this.selected;
    return id ? this.edit((d) => d.setAccidental(id, a)) : Promise.resolve();
  }
  remove(): Promise<void> {
    const id = this.selected;
    return id ? this.edit((d) => d.deleteNote(id)) : Promise.resolve();
  }
  insert(): Promise<void> {
    const id = this.selected;
    return id ? this.edit((d) => d.insertNote(id)) : Promise.resolve();
  }
  setTempo(bpm: number): Promise<void> {
    if (!Number.isFinite(bpm) || bpm <= 0) return Promise.resolve();
    this.tempo = Math.round(bpm);
    return this.edit((d) => d.setTempo(bpm));
  }

  async save(reviewed: boolean): Promise<void> {
    if (!this.score || !this.doc) return;
    this.saving = true;
    try {
      await api.saveReview(this.score.id, this.doc.toString(), reviewed, this.title);
      this.dirty = false;
      this.score = await api.getScore(this.score.id);
    } finally {
      this.saving = false;
    }
  }
}

export const review = new ReviewStore();
