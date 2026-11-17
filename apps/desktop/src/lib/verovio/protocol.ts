import type { RawTimemapEntry } from "./timemap";

export interface RenderRequest {
  id: number;
  xml: string;
  pageWidth: number;
  scale: number;
  /** Semitones; affects the engraving (key signature, spelling). */
  transpose: number;
  withMidi: boolean;
}

export interface RenderTimings {
  loadMs: number;
  firstPageMs: number;
  allPagesMs: number;
  totalMs: number;
}

export type WorkerMessage =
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
