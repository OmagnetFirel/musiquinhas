import type { RenderRequest, RenderTimings, ToMeiRequest, WorkerMessage } from "./protocol";
import type { RawTimemapEntry } from "./timemap";

export interface RenderCallbacks {
  onLayout?: (pageCount: number) => void;
  onPage?: (page: number, svg: string) => void;
}

export interface RenderResult {
  pages: string[];
  midi: string | null;
  timemap: RawTimemapEntry[];
  timings: RenderTimings;
}

let worker: Worker | null = null;
let idleTimer: ReturnType<typeof setTimeout> | null = null;

/**
 * The worker holds Verovio's WASM heap (100+ MB once a score was rendered). Rendered pages
 * live in the DOM, so the worker is shut down after a minute without jobs and started again
 * on the next render (~1 s). Keeps idle memory low (docs/adr/0017).
 */
const IDLE_MS = 60_000;

function touch(): void {
  if (idleTimer) clearTimeout(idleTimer);
  idleTimer = null;
}

function scheduleIdle(): void {
  touch();
  idleTimer = setTimeout(() => {
    if (pending.size === 0 && worker) {
      worker.terminate();
      worker = null;
    }
  }, IDLE_MS);
}
let nextId = 1;
let version = "";
const pending = new Map<
  number,
  {
    channel: string;
    cb: RenderCallbacks;
    pages: string[];
    resolve: (r: RenderResult) => void;
    resolveMei?: (mei: string) => void;
    reject: (e: Error) => void;
  }
>();

function getWorker(): Worker {
  touch();
  if (worker) return worker;
  worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
  worker.onmessage = (e: MessageEvent<WorkerMessage>) => {
    const m = e.data;
    if (m.type === "ready") {
      version = m.version;
      return;
    }
    const job = pending.get(m.id);
    if (!job) return;
    switch (m.type) {
      case "layout":
        job.pages = new Array<string>(m.pageCount).fill("");
        job.cb.onLayout?.(m.pageCount);
        break;
      case "page":
        job.pages[m.page - 1] = m.svg;
        job.cb.onPage?.(m.page, m.svg);
        break;
      case "done":
        pending.delete(m.id);
        if (pending.size === 0) scheduleIdle();
        job.resolve({ pages: job.pages, midi: m.midi, timemap: m.timemap, timings: m.timings });
        break;
      case "mei":
        pending.delete(m.id);
        if (pending.size === 0) scheduleIdle();
        job.resolveMei?.(m.mei);
        break;
      case "error":
        pending.delete(m.id);
        if (pending.size === 0) scheduleIdle();
        job.reject(new Error(m.message));
        break;
    }
  };
  return worker;
}

/** Starts the worker ahead of a render (e.g. when a score is about to open). */
export function warmUpVerovio(): void {
  getWorker();
}

export function verovioVersion(): string {
  return version;
}

/**
 * Renders a score. A newer call on the same `channel` (one per view) supersedes older ones,
 * which reject with an AbortError.
 */
export function renderScore(
  req: Omit<RenderRequest, "id">,
  cb: RenderCallbacks = {},
  channel = "player",
): Promise<RenderResult> {
  const id = nextId++;
  for (const [oldId, job] of pending) {
    if (job.channel !== channel) continue;
    pending.delete(oldId);
    job.reject(new DOMException("superseded", "AbortError"));
  }
  return new Promise((resolve, reject) => {
    pending.set(id, { channel, cb, pages: [], resolve, reject });
    getWorker().postMessage({ ...req, id } satisfies RenderRequest);
  });
}

/** Converts MusicXML (or MEI) to Verovio MEI with stable ids, for editing. */
export function toMei(data: string): Promise<string> {
  const id = nextId++;
  return new Promise((resolveMei, reject) => {
    pending.set(id, {
      channel: `mei-${id}`,
      cb: {},
      pages: [],
      resolve: () => {},
      resolveMei,
      reject,
    });
    getWorker().postMessage({ type: "toMei", id, data } satisfies ToMeiRequest);
  });
}
