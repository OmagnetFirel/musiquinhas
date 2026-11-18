/// <reference lib="webworker" />
/**
 * Verovio runs in a worker so layout never blocks the UI. Output is streamed:
 * first page as soon as it is ready (fast first paint), then the rest, then MIDI + timemap.
 */
import createVerovioModule from "verovio/wasm";
import { VerovioToolkit } from "verovio/esm";
import type { WorkerMessage, WorkerRequest } from "./protocol";

declare const self: DedicatedWorkerGlobalScope;

const post = (m: WorkerMessage) => self.postMessage(m);

const WARMUP = `<?xml version="1.0" encoding="UTF-8"?><score-partwise version="4.0"><part-list><score-part id="P1"><part-name>x</part-name></score-part></part-list><part id="P1"><measure number="1"><attributes><divisions>1</divisions><key><fifths>0</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef></attributes><note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><type>whole</type></note></measure></part></score-partwise>`;

const ready: Promise<VerovioToolkit> = createVerovioModule().then((mod) => {
  const tk = new VerovioToolkit(mod);
  // Warm the JIT and font tables so the first real render is fast.
  tk.setOptions({ font: "Leland" });
  tk.loadData(WARMUP);
  tk.renderToSVG(1);
  tk.renderToMIDI();
  post({ type: "ready", version: tk.getVersion() });
  return tk;
});

self.onmessage = async (e: MessageEvent<WorkerRequest>) => {
  const req = e.data;
  const tk = await ready;

  if (req.type === "toMei") {
    try {
      tk.setOptions({ xmlIdSeed: 1, transpose: "" });
      if (!tk.loadData(req.data)) throw new Error(tk.getLog() || "Falha ao ler a partitura");
      post({ type: "mei", id: req.id, mei: tk.getMEI({ removeIds: false }) });
    } catch (err) {
      post({ type: "error", id: req.id, message: String(err) });
    }
    return;
  }

  try {
    const t0 = performance.now();
    tk.setOptions({
      font: "Leland",
      pageWidth: req.pageWidth,
      pageHeight: 60000,
      adjustPageHeight: true,
      pageMarginLeft: req.snippet ? 10 : 40,
      pageMarginRight: req.snippet ? 10 : 40,
      pageMarginTop: req.snippet ? 10 : 40,
      pageMarginBottom: req.snippet ? 10 : 40,
      scale: req.scale,
      breaks: "auto",
      footer: "none",
      header: req.snippet ? "none" : "auto",
      adjustPageWidth: !!req.snippet,
      svgViewBox: true,
      svgHtml5: true,
      xmlIdSeed: 1,
      transpose: req.transpose
        ? req.transpose > 0
          ? `+${req.transpose}`
          : `${req.transpose}`
        : "",
    });
    if (!tk.loadData(req.data)) {
      post({ type: "error", id: req.id, message: tk.getLog() || "Falha ao ler o MusicXML" });
      return;
    }
    const tLoad = performance.now();
    const pageCount = tk.getPageCount();
    post({ type: "layout", id: req.id, pageCount });

    let tFirst = 0;
    for (let p = 1; p <= pageCount; p++) {
      post({ type: "page", id: req.id, page: p, svg: tk.renderToSVG(p, false) });
      if (p === 1) tFirst = performance.now();
    }
    const tPages = performance.now();

    const midi = req.withMidi ? tk.renderToMIDI() : null;
    const timemap = tk.renderToTimemap({ includeMeasures: true });
    const tEnd = performance.now();

    post({
      type: "done",
      id: req.id,
      midi,
      timemap,
      timings: {
        loadMs: tLoad - t0,
        firstPageMs: tFirst - t0,
        allPagesMs: tPages - t0,
        totalMs: tEnd - t0,
      },
    });
  } catch (err) {
    post({ type: "error", id: req.id, message: String(err) });
  }
};
