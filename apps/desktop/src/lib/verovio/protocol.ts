import type { RawTimemapEntry } from "./timemap";

export interface RenderRequest {
  type?: "render";
  id: number;
  /** MusicXML or MEI (Verovio detects the format). */
  data: string;
  pageWidth: number;
  scale: number;
  /** Semitones; affects the engraving (key signature, spelling). */
  transpose: number;
  withMidi: boolean;
  /** Short examples (lessons): page as wide as the music, no title header. */
  snippet?: boolean;
}

export interface RenderTimings {
  loadMs: number;
  firstPageMs: number;
  allPagesMs: number;
  totalMs: number;
}

export interface ToMeiRequest {
  type: "toMei";
  id: number;
  data: string;
}

export type WorkerRequest = RenderRequest | ToMeiRequest;

export type WorkerMessage =
  | { type: "mei"; id: number; mei: string }
  | { type: "ready"; version: string }
  | { type: "layout"; id: number; pageCount: number }
  | { type: "page"; id: number; page: number; svg: string }
  | {
      type: "done";
      id: number;
      midi: string | null;
      timemap: RawTimemapEntry[];
      timings: RenderTimings;
    }
  | { type: "error"; id: number; message: string };
