/**
 * PDF import flow state: inspection/classification, the optional OMR module and the
 * running recognition job.
 */
import {
  api,
  hasBackend,
  onImportJob,
  onModule,
  type JobProgress,
  type ModuleProgress,
  type OmrStatus,
  type PdfInspection,
  type PdfKind,
} from "./ipc";

export type Region = [number, number, number, number];

export const STAGE_LABEL: Record<string, string> = {
  prepare: "Preparando",
  vector: "Lendo os símbolos direto do PDF",
  rasterize: "Convertendo a página em imagem (300 dpi)",
  omr: "Reconhecendo a partitura",
  ocr: "Lendo o texto e os acordes (OCR)",
  save: "Salvando",
  done: "Pronto",
};

/** Audiveris step names → short PT-BR descriptions. */
export const OMR_STEP_LABEL: Record<string, string> = {
  LOAD: "carregando",
  BINARY: "binarizando a imagem",
  SCALE: "medindo a escala",
  GRID: "encontrando as pautas",
  HEADERS: "claves e armaduras",
  STEM_SEEDS: "hastes",
  BEAMS: "barras de ligação",
  LEDGERS: "linhas suplementares",
  HEADS: "cabeças de nota",
  STEMS: "hastes",
  REDUCTION: "conferindo símbolos",
  CUE_BEAMS: "notas pequenas",
  TEXTS: "textos (andamento, letra, cifras)",
  MEASURES: "compassos",
  CHORDS: "acordes",
  CURVES: "ligaduras",
  SYMBOLS: "símbolos",
  LINKS: "ligando símbolos",
  RHYTHMS: "ritmo",
  PAGE: "montando a página",
};

class OmrStore {
  status = $state<OmrStatus | null>(null);
  module = $state<ModuleProgress | null>(null);
  moduleError = $state<string | null>(null);

  path = $state<string | null>(null);
  inspection = $state<PdfInspection | null>(null);
  inspecting = $state(false);
  /** User's choice; starts as the classifier's guess. */
  kind = $state<PdfKind>("score");

  job = $state<number | null>(null);
  progress = $state<JobProgress | null>(null);
  error = $state<string | null>(null);

  private listening = false;
  private onDone: ((id: string, duplicate: boolean, kind: "score" | "chart") => void) | null = null;

  async init(): Promise<void> {
    if (!hasBackend()) return;
    if (!this.listening) {
      this.listening = true;
      await onModule(
        (p) => (this.module = p),
        (ok, error) => {
          this.module = null;
          this.moduleError = ok ? null : error;
          void this.refresh();
        },
      );
      await onImportJob(
        (p) => {
          if (p.job === this.job) this.progress = p;
        },
        (d) => {
          if (d.job !== this.job) return;
          this.job = null;
          this.progress = null;
          const id = d.scoreId ?? d.chartId;
          if (d.error) this.error = d.error;
          else if (id) {
            // The file is imported: the Import screen goes back to the drop zone for the next one.
            this.reset();
            this.onDone?.(id, d.duplicate, d.chartId ? "chart" : "score");
          }
        },
      );
    }
    await this.refresh();
  }

  async refresh(): Promise<void> {
    this.status = await api.omrStatus();
  }

  async install(): Promise<void> {
    this.moduleError = null;
    this.module = { stage: "download", received: 0, total: this.status?.downloadBytes ?? 1 };
    try {
      await api.omrInstall();
    } catch (e) {
      this.module = null;
      this.moduleError = String(e);
    }
  }

  async uninstall(): Promise<void> {
    await api.omrUninstall();
    await this.refresh();
  }

  async inspect(path: string): Promise<void> {
    this.path = path;
    this.inspection = null;
    this.error = null;
    this.inspecting = true;
    try {
      this.inspection = await api.pdfInspect(path);
      this.kind = this.inspection.kind;
    } catch (e) {
      this.error = String(e);
    } finally {
      this.inspecting = false;
    }
  }

  reset(): void {
    this.path = null;
    this.inspection = null;
    this.error = null;
  }

  async start(
    page: number | null,
    region: Region | null,
    onDone: (id: string, duplicate: boolean, kind: "score" | "chart") => void,
  ): Promise<void> {
    if (!this.path) return;
    this.error = null;
    this.onDone = onDone;
    this.progress = { job: 0, stage: "prepare", progress: 0, detail: null };
    try {
      this.job =
        this.kind === "chord_chart"
          ? await api.chartImport(this.path)
          : await api.pdfImport(this.path, page, region);
    } catch (e) {
      this.progress = null;
      this.error = String(e);
    }
  }

  async cancel(): Promise<void> {
    if (this.job !== null) await api.importCancel(this.job);
  }
}

export const omr = new OmrStore();

export function formatMB(bytes: number): string {
  return `${(bytes / 1e6).toFixed(0)} MB`;
}
