/** Metrics screen state: overview of every session plus the selected piece's details. */
import { hasBackend, metricsApi, type MetricsOverview, type ScoreMetrics } from "./ipc";

class MetricsStore {
  overview = $state<MetricsOverview | null>(null);
  scoreId = $state<string | null>(null);
  score = $state<ScoreMetrics | null>(null);
  loading = $state(false);
  error = $state<string | null>(null);
  message = $state<string | null>(null);

  async refresh(): Promise<void> {
    if (!hasBackend()) return;
    this.loading = true;
    this.error = null;
    try {
      this.overview = await metricsApi.overview();
      const ids = this.overview.scores.map((s) => s.scoreId);
      if (!this.scoreId || !ids.includes(this.scoreId)) this.scoreId = ids[0] ?? null;
      await this.loadScore();
    } catch (e) {
      this.error = String(e);
    } finally {
      this.loading = false;
    }
  }

  async select(id: string): Promise<void> {
    this.scoreId = id;
    await this.loadScore();
  }

  private async loadScore(): Promise<void> {
    this.score = this.scoreId ? await metricsApi.score(this.scoreId) : null;
  }

  async seed(): Promise<number> {
    const n = await metricsApi.seed();
    await this.refresh();
    return n;
  }

  async clearSimulated(): Promise<number> {
    const n = await metricsApi.clearSimulated();
    await this.refresh();
    return n;
  }
}

export const metrics = new MetricsStore();
