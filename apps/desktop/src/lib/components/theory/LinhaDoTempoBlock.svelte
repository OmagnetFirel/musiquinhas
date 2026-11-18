<script lang="ts">
  import Frame from "./Frame.svelte";
  import { t } from "../../i18n";
  import { parseTimeline } from "../../theory/timeline";

  let { props, body }: { props: Record<string, string>; body: string } = $props();

  const periods = $derived(parseTimeline(body));
  const min = $derived(Math.min(...periods.map((p) => p.from)));
  const max = $derived(Math.max(...periods.map((p) => p.to)));
  const pct = (y: number) => ((y - min) / (max - min || 1)) * 100;
  let selected = $state(0);
  // One violet hue in growing intensity: periods read as a sequence, not as categories.
  const tint = (i: number) =>
    `color-mix(in srgb, var(--brand) ${18 + Math.round((i / Math.max(1, periods.length - 1)) * 50)}%, var(--surface-0))`;
</script>

<Frame caption={props.legenda}>
  <div class="relative mb-1 h-11" role="tablist" aria-label={t("theory.timeline")}>
    {#each periods as p, i (p.name)}
      <button
        type="button"
        role="tab"
        aria-selected={selected === i}
        class="absolute top-0 h-full overflow-hidden rounded-[4px] border-2 px-1 text-left text-[11px] font-medium text-ink {selected ===
        i
          ? 'border-brand'
          : 'border-transparent'}"
        style="left: {pct(p.from)}%; width: calc({pct(p.to) -
          pct(p.from)}% - 2px); background: {tint(i)}"
        title={`${p.name} (${p.label})`}
        onclick={() => (selected = i)}
      >
        <span class="block truncate">{p.name}</span>
      </button>
    {/each}
  </div>
  <div class="tabular mb-4 flex justify-between text-xs text-ink-muted">
    <span>{min}</span><span>{max === new Date().getFullYear() ? t("theory.today") : max}</span>
  </div>
  <ol class="mb-4 flex flex-wrap gap-1.5">
    {#each periods as p, i (p.name)}
      <li>
        <button
          type="button"
          class="rounded-pill border px-2.5 py-0.5 text-xs {selected === i
            ? 'border-brand bg-nav-active-bg text-nav-active-fg'
            : 'border-border text-ink-2 hover:bg-surface-2'}"
          onclick={() => (selected = i)}>{p.name}</button
        >
      </li>
    {/each}
  </ol>
  {#each periods.filter((_, i) => i === selected) as p (p.name)}
    <div aria-live="polite">
      <h4 class="text-base text-ink">
        {p.name} <span class="tabular text-sm font-normal text-ink-muted">· {p.label}</span>
      </h4>
      <p class="mt-1 text-sm text-ink-2">{p.description}</p>
      {#if p.composers.length}
        <p class="mt-2 text-xs text-ink-muted">
          <span class="font-medium text-ink-2">{t("theory.composers")}:</span>
          {p.composers.join(", ")}
        </p>
      {/if}
    </div>
  {/each}
</Frame>
