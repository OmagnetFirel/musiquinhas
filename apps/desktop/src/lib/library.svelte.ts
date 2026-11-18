import { open } from "@tauri-apps/plugin-dialog";
import { api, hasBackend, type ChartSummary, type ScoreSummary } from "./ipc";

export const IMPORT_EXTENSIONS = ["musicxml", "mxl", "xml"];

class LibraryStore {
  scores = $state<ScoreSummary[]>([]);
  charts = $state<ChartSummary[]>([]);
  loading = $state(false);
  message = $state<{ kind: "good" | "warning" | "critical"; text: string } | null>(null);

  async refresh(): Promise<void> {
    if (!hasBackend()) return;
    this.loading = true;
    try {
      [this.scores, this.charts] = await Promise.all([api.listScores(), api.chartList()]);
    } finally {
      this.loading = false;
    }
  }

  /** Imports files and returns the id of the last imported score. */
  async importPaths(paths: string[]): Promise<string | null> {
    let last: string | null = null;
    for (const path of paths) {
      const name = path.split(/[\\/]/).pop() ?? path;
      try {
        const { score, duplicate } = await api.importScore(path);
        last = score.id;
        this.message = duplicate
          ? { kind: "warning", text: `“${score.title}” já estava na biblioteca` }
          : { kind: "good", text: `“${score.title}” importada` };
      } catch (e) {
        this.message = { kind: "critical", text: `${name}: ${String(e)}` };
      }
    }
    await this.refresh();
    return last;
  }

  async pickAndImport(): Promise<string | null> {
    const picked = await open({
      multiple: true,
      directory: false,
      filters: [{ name: "Partituras MusicXML", extensions: IMPORT_EXTENSIONS }],
    });
    if (!picked) return null;
    return this.importPaths(Array.isArray(picked) ? picked : [picked]);
  }

  async removeChart(id: string): Promise<void> {
    await api.chartDelete(id);
    await this.refresh();
  }

  async remove(id: string): Promise<void> {
    await api.deleteScore(id);
    await this.refresh();
  }
}

export const library = new LibraryStore();
