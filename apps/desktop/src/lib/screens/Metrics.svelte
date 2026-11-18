<script lang="ts">
  import IconFlag from "@tabler/icons-svelte/icons/flag";
  import IconGauge from "@tabler/icons-svelte/icons/gauge";
  import IconRoute from "@tabler/icons-svelte/icons/route";
  import IconTarget from "@tabler/icons-svelte/icons/target";
  import IconFlask from "@tabler/icons-svelte/icons/flask";
  import IconTrash from "@tabler/icons-svelte/icons/trash";
  import Button from "../components/Button.svelte";
  import ChartCard from "../components/ChartCard.svelte";
  import EChart from "../components/EChart.svelte";
  import { t } from "../i18n";
  import type { MilestoneKind, MilestoneView } from "../ipc";
  import { library } from "../library.svelte";
  import { metrics } from "../metrics.svelte";
  import { router } from "../router.svelte";
  import {
    heatmapOption,
    passageLabel,
    passagesOption,
    perScoreOption,
    tempoOption,
    weakest,
    weeklyOption,
  } from "../metrics/charts";
  import {
    fmtDay,
    fmtFullDay,
    fmtLongDay,
    fmtMinutes,
    fmtPct,
    fmtSessions,
  } from "../metrics/format";

  $effect(() => {
    void library.refresh();
    void metrics.refresh();
  });

  const o = $derived(metrics.overview);
  const m = $derived(metrics.score);
  const titles = $derived(new Map(library.scores.map((s) => [s.id, s.title])));
  const title = (id: string) => titles.get(id) ?? t("metrics.removedScore");
  const weak = $derived(m ? weakest(m) : []);

  const MILESTONE_ICON: Record<MilestoneKind, typeof IconFlag> = {
    first_session: IconFlag,
    reached_original_tempo: IconGauge,
    full_run_through: IconRoute,
    high_accuracy: IconTarget,
  };
  function milestoneDetail(ms: MilestoneView): string {
    if (ms.value === null) return "";
    return ms.kind === "reached_original_tempo" ? ` (♩ = ${ms.value})` : ` (${fmtPct(ms.value)})`;
  }

  // Literal class names so Tailwind generates them.
  const HEAT = ["bg-heat-0", "bg-heat-1", "bg-heat-2", "bg-heat-3", "bg-heat-4"];

  // Big totals in whole hours, so the tile stays on one line.
  const fmtTotal = (min: number) => (min >= 600 ? `${Math.floor(min / 60)} h` : fmtMinutes(min));

  const dev = import.meta.env.DEV;
  async function seed(): Promise<void> {
    try {
      metrics.message = t("metrics.seeded", { n: await metrics.seed() });
    } catch (e) {
      metrics.message = `✕ ${String(e)}`;
    }
  }
  async function clear(): Promise<void> {
    metrics.message = t("metrics.cleared", { n: await metrics.clearSimulated() });
  }
</script>

<header class="mb-8">
  <h1 class="text-2xl text-ink">{t("nav.metrics")}</h1>
  <p class="mt-1 text-sm text-ink-2">{t("screens.metrics")}</p>
</header>

{#if metrics.error}
  <p class="mb-4 text-sm text-critical">✕ {metrics.error}</p>
{/if}
{#if metrics.message}
  <p role="status" class="mb-4 text-sm text-ink-2">{metrics.message}</p>
{/if}

{#if o && o.totals.sessions === 0}
  <div
    class="rounded-card border border-border bg-card-bg px-6 py-10 text-center shadow-card"
    data-testid="metrics-empty"
  >
    <p class="text-ink">{t("metrics.empty")}</p>
    <p class="mx-auto mt-1 max-w-md text-sm text-ink-muted">{t("metrics.emptyHint")}</p>
    <Button class="mt-5" onclick={() => router.go("library")}>{t("metrics.goPractice")}</Button>
  </div>
{:else if o}
  <dl class="mb-6 grid grid-cols-2 gap-4 md:grid-cols-4">
    {#each [[t("metrics.totalTime"), fmtTotal(o.totals.minutes)], [t("metrics.daysPracticed"), String(o.totals.days)], [t("metrics.pieces"), String(o.totals.scores)], [t("metrics.sessions"), String(o.totals.sessions)]] as [label, value] (label)}
      <div class="rounded-card border border-border bg-card-bg px-4 py-3 shadow-card">
        <dt class="text-xs text-ink-muted">{label}</dt>
        <dd class="tabular mt-1 text-2xl font-semibold text-ink">{value}</dd>
      </div>
    {/each}
  </dl>

  <ChartCard class="mb-6" title={t("metrics.heatmap")} hint={t("metrics.heatmapHint")}>
    {#snippet chart()}
      <EChart height={150} label={t("metrics.heatmap")} build={(p) => heatmapOption(o, p)} />
    {/snippet}
    {#snippet table()}
      <table class="w-full text-sm">
        <thead class="text-left text-xs text-ink-muted">
          <tr
            ><th class="py-1">{t("metrics.date")}</th><th>{t("metrics.time")}</th><th
              >{t("metrics.sessions")}</th
            ></tr
          >
        </thead>
        <tbody class="tabular text-ink-2">
          {#each [...o.days].reverse() as d (d.date)}
            <tr class="border-t border-border">
              <td class="py-1">{fmtFullDay(d.date)}</td><td>{fmtMinutes(d.minutes)}</td><td
                >{d.sessions}</td
              >
            </tr>
          {/each}
        </tbody>
      </table>
    {/snippet}
    {#snippet footer()}
      <div
        class="mt-2 flex items-center justify-end gap-1.5 text-xs text-ink-muted"
        title={t("metrics.levels")}
      >
        {t("metrics.less")}
        {#each HEAT as cls (cls)}
          <span class="inline-block size-3 rounded-[2px] {cls}"></span>
        {/each}
        {t("metrics.more")}
      </div>
    {/snippet}
  </ChartCard>

  <div class="mb-6 grid gap-6 lg:grid-cols-2">
    <ChartCard title={t("metrics.weekly")} hint={t("metrics.weeklyHint")}>
      {#snippet chart()}
        <EChart height={220} label={t("metrics.weekly")} build={(p) => weeklyOption(o, p)} />
      {/snippet}
      {#snippet table()}
        <table class="w-full text-sm">
          <thead class="text-left text-xs text-ink-muted">
            <tr><th class="py-1">{t("metrics.week")}</th><th>{t("metrics.time")}</th></tr>
          </thead>
          <tbody class="tabular text-ink-2">
            {#each [...o.weeks].reverse() as w (w.start)}
              <tr class="border-t border-border">
                <td class="py-1">{t("metrics.weekOf", { day: fmtDay(w.start) })}</td><td
                  >{fmtMinutes(w.minutes)}</td
                >
              </tr>
            {/each}
          </tbody>
        </table>
      {/snippet}
    </ChartCard>

    <ChartCard title={t("metrics.perScore")}>
      {#snippet chart()}
        <EChart
          height={Math.max(120, Math.min(o.scores.length, 8) * 34 + 16)}
          label={t("metrics.perScore")}
          build={(p) => perScoreOption(o, titles, p)}
        />
      {/snippet}
      {#snippet table()}
        <table class="w-full text-sm">
          <thead class="text-left text-xs text-ink-muted">
            <tr
              ><th class="py-1">{t("metrics.piece")}</th><th>{t("metrics.time")}</th><th
                >{t("metrics.sessions")}</th
              ></tr
            >
          </thead>
          <tbody class="tabular text-ink-2">
            {#each o.scores as s (s.scoreId)}
              <tr class="border-t border-border">
                <td class="py-1">{title(s.scoreId)}</td><td>{fmtMinutes(s.minutes)}</td><td
                  >{s.sessions}</td
                >
              </tr>
            {/each}
          </tbody>
        </table>
      {/snippet}
    </ChartCard>
  </div>

  <section class="mb-6 rounded-card border border-border bg-card-bg p-5 shadow-card">
    <h2 class="text-lg text-ink">{t("metrics.milestones")}</h2>
    <p class="mt-0.5 mb-3 text-xs text-ink-muted">{t("metrics.milestonesHint")}</p>
    {#if o.milestones.length}
      <ul class="grid gap-2 md:grid-cols-2">
        {#each o.milestones.slice(0, 10) as ms (`${ms.scoreId}-${ms.kind}`)}
          {@const Icon = MILESTONE_ICON[ms.kind]}
          <li class="flex items-start gap-3 rounded-input bg-surface-0 px-3 py-2">
            <Icon size={18} stroke={1.75} class="mt-0.5 shrink-0 text-brand" />
            <div class="min-w-0 text-sm">
              <p class="text-ink">{t(`metrics.milestone.${ms.kind}`)}{milestoneDetail(ms)}</p>
              <p class="truncate text-xs text-ink-muted">
                {title(ms.scoreId)} · {fmtLongDay(ms.date)}
              </p>
            </div>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="text-sm text-ink-muted">{t("metrics.milestonesNone")}</p>
    {/if}
  </section>

  {#if m && metrics.scoreId}
    <div class="mb-4 flex flex-wrap items-end gap-4">
      <label class="flex flex-col gap-1 text-xs text-ink-muted">
        {t("metrics.piece")}
        <select
          class="h-9 min-w-56 rounded-input border border-input-border bg-input-bg px-2 text-sm text-ink"
          value={metrics.scoreId}
          onchange={(e) => void metrics.select(e.currentTarget.value)}
        >
          {#each o.scores as s (s.scoreId)}<option value={s.scoreId}>{title(s.scoreId)}</option
            >{/each}
        </select>
      </label>
      <p class="tabular pb-2 text-sm text-ink-2">
        {fmtMinutes(m.minutes)} · {fmtSessions(m.sessions)}
      </p>
    </div>

    <div class="mb-6 grid gap-6 lg:grid-cols-2">
      <ChartCard
        title={t("metrics.tempo")}
        hint={m.firstBpm !== null && m.bestBpm !== null
          ? `${t("metrics.tempoFromTo", { from: m.firstBpm, to: m.bestBpm })} · ${t("metrics.tempoHint")}`
          : t("metrics.tempoHint")}
      >
        {#snippet chart()}
          {#key m}
            <EChart height={240} label={t("metrics.tempo")} build={(p) => tempoOption(m, p)} />
          {/key}
        {/snippet}
        {#snippet table()}
          <table class="w-full text-sm">
            <thead class="text-left text-xs text-ink-muted">
              <tr
                ><th class="py-1">{t("metrics.date")}</th><th>{t("metrics.bpm")}</th><th
                  >{t("metrics.accuracy")}</th
                ></tr
              >
            </thead>
            <tbody class="tabular text-ink-2">
              {#each [...m.tempo].reverse() as pt (pt.date)}
                <tr class="border-t border-border">
                  <td class="py-1">{fmtFullDay(pt.date)}</td><td>{pt.bpm}</td><td
                    >{pt.accuracy === null ? "–" : fmtPct(pt.accuracy)}</td
                  >
                </tr>
              {/each}
            </tbody>
          </table>
        {/snippet}
      </ChartCard>

      <ChartCard
        title={t("metrics.passages")}
        hint={m.passageSessions ? t("metrics.passagesHint", { n: m.passageSessions }) : undefined}
      >
        {#snippet chart()}
          {#if m.passages.length}
            {#key m}
              <EChart
                height={240}
                label={t("metrics.passages")}
                build={(p) => passagesOption(m, p)}
              />
            {/key}
          {:else}
            <p class="py-16 text-center text-sm text-ink-muted">{t("metrics.passagesNone")}</p>
          {/if}
        {/snippet}
        {#snippet table()}
          <table class="w-full text-sm">
            <thead class="text-left text-xs text-ink-muted">
              <tr
                ><th class="py-1">{t("metrics.passage")}</th><th>{t("metrics.notes")}</th><th
                  >{t("metrics.accuracy")}</th
                ></tr
              >
            </thead>
            <tbody class="tabular text-ink-2">
              {#each m.passages as x (x.from)}
                <tr class="border-t border-border">
                  <td class="py-1">{passageLabel(x.from, x.to)}</td><td>{x.right}/{x.judged}</td><td
                    >{fmtPct(x.accuracy)}</td
                  >
                </tr>
              {/each}
            </tbody>
          </table>
        {/snippet}
        {#snippet footer()}
          {#if m.passages.length}
            <p class="mt-3 text-sm text-ink-2">
              {#if weak.length}
                <span class="font-medium text-ink">{t("metrics.reinforce")}:</span>
                {weak
                  .map((x) => `${passageLabel(x.from, x.to)} (${fmtPct(x.accuracy)})`)
                  .join(" · ")}
              {:else}
                <span class="text-good">✓</span> {t("metrics.allGood")}
              {/if}
            </p>
          {/if}
        {/snippet}
      </ChartCard>
    </div>
  {/if}
{/if}

{#if dev}
  <section
    class="mt-10 flex flex-wrap items-center gap-3 border-t border-border pt-4 text-xs text-ink-muted"
  >
    <span class="font-medium">{t("metrics.dev")}</span>
    <Button variant="ghost" onclick={seed}
      ><IconFlask size={16} stroke={1.75} />{t("metrics.seed")}</Button
    >
    <Button variant="ghost" onclick={clear}
      ><IconTrash size={16} stroke={1.75} />{t("metrics.clear")}</Button
    >
  </section>
{/if}
