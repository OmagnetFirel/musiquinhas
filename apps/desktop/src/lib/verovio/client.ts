import type { RenderRequest, RenderTimings, WorkerMessage } from "./protocol";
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
let nextId = 1;
let version = "";
const pending = new Map<
  number,
  {
    cb: RenderCallbacks;
    pages: string[];
    resolve: (r: RenderResult) => void;
    reject: (e: Error) => void;
  }
>();

function getWorker(): Worker {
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
        job.resolve({ pages: job.pages, midi: m.midi, timemap: m.timemap, timings: m.timings });
        break;
      case "error":
        pending.delete(m.id);
        job.reject(new Error(m.message));
        break;
    }
  };
  return worker;
}

/** Starts the worker early so Verovio is warm when the first score opens. */
export function warmUpVerovio(): void {
  getWorker();
}

export function verovioVersion(): string {
  return version;
}

/** Renders a score. A newer call supersedes older ones (they never resolve). */
export function renderScore(
  req: Omit<RenderRequest, "id">,
  cb: RenderCallbacks = {},
): Promise<RenderResult> {
  const id = nextId++;
  for (const [oldId, job] of pending) {
    pending.delete(oldId);
    job.reject(new DOMException("superseded", "AbortError"));
  }
  return new Promise((resolve, reject) => {
    pending.set(id, { cb, pages: [], resolve, reject });
    getWorker().postMessage({ ...req, id } satisfies RenderRequest);
  });
}
