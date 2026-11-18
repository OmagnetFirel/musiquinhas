<script lang="ts">
  import type { Snippet } from "svelte";
  import IconTable from "@tabler/icons-svelte/icons/table";
  import IconChartBar from "@tabler/icons-svelte/icons/chart-bar";
  import { t } from "../i18n";

  interface Props {
    title: string;
    hint?: string;
    /** The chart; `table` is its accessible alternative (same data). */
    chart: Snippet;
    table: Snippet;
    footer?: Snippet;
    class?: string;
  }
  let { title, hint, chart, table, footer, class: cls = "" }: Props = $props();
  let asTable = $state(false);
</script>

<section class="rounded-card border border-border bg-card-bg p-5 shadow-card {cls}">
  <header class="mb-3 flex items-start gap-3">
    <div class="min-w-0 flex-1">
      <h2 class="text-lg text-ink">{title}</h2>
      {#if hint}<p class="mt-0.5 text-xs text-ink-muted">{hint}</p>{/if}
    </div>
    <button
      type="button"
      class="inline-flex shrink-0 items-center gap-1.5 rounded-input px-2 py-1 text-xs text-ink-2 hover:bg-btn-ghost-hover"
      aria-pressed={asTable}
      onclick={() => (asTable = !asTable)}
    >
      {#if asTable}
        <IconChartBar size={14} stroke={1.75} />{t("metrics.showChart")}
      {:else}
        <IconTable size={14} stroke={1.75} />{t("metrics.showTable")}
      {/if}
    </button>
  </header>
  {#if asTable}
    <div class="max-h-72 overflow-y-auto">{@render table()}</div>
  {:else}
    {@render chart()}
  {/if}
  {#if footer}{@render footer()}{/if}
</section>
