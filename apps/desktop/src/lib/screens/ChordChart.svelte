<script lang="ts">
  import IconPlayerPlayFilled from "@tabler/icons-svelte/icons/player-play-filled";
  import IconPlayerPauseFilled from "@tabler/icons-svelte/icons/player-pause-filled";
  import IconMinus from "@tabler/icons-svelte/icons/minus";
  import IconPlus from "@tabler/icons-svelte/icons/plus";
  import IconTrash from "@tabler/icons-svelte/icons/trash";
  import IconFileText from "@tabler/icons-svelte/icons/file-text";
  import Button from "../components/Button.svelte";
  import Toggle from "../components/Toggle.svelte";
  import { METERS, PATTERNS, chartStore as cs } from "../chart.svelte";
  import { INSTRUMENTS, INSTRUMENT_GROUPS } from "../instruments";
  import { functionStyle, transposeSymbol } from "../music/chords";
  import { player, TRANSPOSE_RANGE } from "../player.svelte";
  import { settings } from "../settings.svelte";
  import { t } from "../i18n";

  // Smooth "now" for the current-chord highlight between 60 Hz updates.
  let now = $state(performance.now());
  $effect(() => {
    let raf = 0;
    const f = (ts: number) => {
      now = ts;
      raf = requestAnimationFrame(f);
    };
    raf = requestAnimationFrame(f);
    return () => cancelAnimationFrame(raf);
  });

  const flat = $derived(cs.flat);
  const current = $derived(cs.currentFlatIndex(player.estimateTick(now)));
  const transpose = $derived(player.mode === "chart" ? player.transpose : 0);
  const isThisLoaded = $derived(player.mode === "chart" && player.chartId === cs.chart?.meta.id);

  function flatIndex(si: number, li: number, ci: number): number {
    return flat.findIndex((f) => f.ref.section === si && f.ref.line === li && f.ref.chord === ci);
  }

  // Keep the current chord in view while playing.
  let lastScrolled = -1;
  $effect(() => {
    if (current < 0 || current === lastScrolled || !player.playing) return;
    lastScrolled = current;
    document.querySelector(`[data-flat="${current}"]`)?.scrollIntoView({
      block: "center",
      behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth",
    });
  });

  const sel = $derived(cs.selected ? cs.chordAt(cs.selected) : null);
  // Writable derived: follows the selection, editable in the input.
  let symbolDraft = $derived(sel?.symbol ?? "");

  const meterKey = (m: [number, number]) => `${m[0]}/${m[1]}`;
  const unitName = $derived(cs.chart?.time_signature[1] === 8 ? "colcheias" : "tempos");
  const totalBeats = $derived(
    flat.filter((f) => !f.chord.unknown).reduce((s, f) => s + f.beats, 0),
  );

  async function togglePlay(): Promise<void> {
    await cs.play();
  }

  async function setTranspose(n: number): Promise<void> {
    if (!isThisLoaded) await cs.load();
    await player.setTranspose(n);
  }

  let defaultBeats = $state(4);
</script>

{#if !cs.chart}
  <p
    class="rounded-card border border-border bg-card-bg px-6 py-12 text-center text-sm text-ink-2 shadow-card"
  >
    {cs.error ?? t("chart.empty")}
  </p>
{:else}
  {@const chart = cs.chart}
  <header class="mb-5 flex items-end justify-between gap-4">
    <div class="min-w-0 flex-1">
      <input
        class="w-full truncate rounded-input border border-transparent bg-transparent font-display text-2xl font-semibold text-ink hover:border-border focus:border-input-border focus:bg-input-bg"
        value={chart.title}
        onchange={(e) => cs.setMeta({ title: e.currentTarget.value })}
        aria-label={t("review.titleLabel")}
      />
      <div class="mt-1 flex items-center gap-2 text-sm text-ink-2">
        {#if chart.review_status === "reviewed"}
          <span
            class="rounded-pill bg-chip-good-bg px-2.5 py-0.5 text-xs font-medium text-chip-good-fg"
            >✓ {t("library.reviewed")}</span
          >
        {:else}
          <span
            class="rounded-pill bg-chip-warning-bg px-2.5 py-0.5 text-xs font-medium text-chip-warning-fg"
            >~ {t("library.needsReview")}</span
          >
        {/if}
        <input
          class="min-w-0 flex-1 rounded-input border border-transparent bg-transparent px-1 text-ink-2 hover:border-border focus:border-input-border focus:bg-input-bg"
          value={chart.composer ?? ""}
          placeholder={t("library.unknownComposer")}
          onchange={(e) => cs.setMeta({ composer: e.currentTarget.value || null })}
          aria-label={t("chart.composer")}
        />
      </div>
    </div>
    <div class="flex shrink-0 items-center gap-2">
      {#if chart.origin}
        <Toggle pressed={cs.showOriginal} onclick={() => (cs.showOriginal = !cs.showOriginal)}>
          <IconFileText size={18} stroke={1.75} />
          {t("chart.original")}
        </Toggle>
      {/if}
      {#if chart.review_status !== "reviewed"}
        <Button variant="secondary" onclick={togglePlay}>
          {#if isThisLoaded && player.playing}<IconPlayerPauseFilled
              size={16}
            />{:else}<IconPlayerPlayFilled size={16} />{/if}
          {isThisLoaded && player.playing ? t("player.pause") : t("player.play")}
        </Button>
        <Button variant="primary" onclick={() => cs.save(true)}>{t("review.markReviewed")}</Button>
      {:else}
        <Button variant="primary" onclick={togglePlay}>
          {#if isThisLoaded && player.playing}<IconPlayerPauseFilled
              size={16}
            />{:else}<IconPlayerPlayFilled size={16} />{/if}
          {isThisLoaded && player.playing ? t("player.pause") : t("player.play")}
        </Button>
      {/if}
    </div>
  </header>

  <!-- Settings -->
  <section
    class="mb-5 flex flex-wrap items-end gap-x-5 gap-y-3 rounded-card border border-border bg-card-bg px-4 py-3 shadow-card"
    aria-label={t("chart.settings")}
  >
    <label class="flex flex-col gap-1 text-xs text-ink-muted">
      {t("chart.bpm")}
      <input
        type="number"
        min="20"
        max="300"
        class="tabular h-9 w-20 rounded-input border border-input-border bg-input-bg px-2 text-sm text-ink"
        value={chart.bpm}
        onchange={(e) => cs.setMeta({ bpm: Number(e.currentTarget.value) || chart.bpm })}
      />
    </label>
    <label class="flex flex-col gap-1 text-xs text-ink-muted">
      {t("chart.meter")}
      <select
        class="h-9 rounded-input border border-input-border bg-input-bg px-2 text-sm text-ink"
        value={meterKey(chart.time_signature)}
        onchange={(e) => {
          const m = METERS.find((x) => meterKey(x) === e.currentTarget.value);
          if (m) cs.setMeta({ time_signature: m });
        }}
      >
        {#each METERS as m (meterKey(m))}<option value={meterKey(m)}>{meterKey(m)}</option>{/each}
      </select>
    </label>
    <label class="flex flex-col gap-1 text-xs text-ink-muted">
      {t("chart.pattern")}
      <select
        class="h-9 rounded-input border border-input-border bg-input-bg px-2 text-sm text-ink"
        value={chart.pattern}
        onchange={(e) => cs.setMeta({ pattern: e.currentTarget.value })}
      >
        {#each PATTERNS as p (p.id)}<option value={p.id}>{p.label}</option>{/each}
      </select>
    </label>
    <label class="flex flex-col gap-1 text-xs text-ink-muted">
      {t("chart.instrument")}
      <select
        class="h-9 rounded-input border border-input-border bg-input-bg px-2 text-sm text-ink"
        value={chart.program}
        onchange={(e) => cs.setMeta({ program: Number(e.currentTarget.value) })}
      >
        {#each INSTRUMENT_GROUPS as g (g)}
          <optgroup label={g}>
            {#each INSTRUMENTS.filter((x) => x.group === g) as i (i.program)}<option
                value={i.program}>{i.name}</option
              >{/each}
          </optgroup>
        {/each}
      </select>
    </label>
    <div class="flex flex-col gap-1 text-xs text-ink-muted">
      {t("chart.allChords")}
      <div class="flex items-center gap-1">
        <select
          class="h-9 rounded-input border border-input-border bg-input-bg px-2 text-sm text-ink"
          bind:value={defaultBeats}
        >
          {#each [1, 2, 3, 4, 6, 8, 12] as b (b)}<option value={b}>{b} {unitName}</option>{/each}
        </select>
        <Button variant="ghost" onclick={() => cs.setAllBeats(defaultBeats)}
          >{t("chart.apply")}</Button
        >
      </div>
    </div>
    <div class="flex flex-col gap-1 text-xs text-ink-muted">
      {t("player.transpose")}
      <div class="flex items-center gap-1">
        <button
          type="button"
          class="grid h-9 w-8 place-items-center rounded-input text-ink-2 hover:bg-surface-2 disabled:opacity-40"
          disabled={transpose <= -TRANSPOSE_RANGE}
          onclick={() => setTranspose(transpose - 1)}
          title={t("player.down")}><IconMinus size={16} /></button
        >
        <span class="tabular w-8 text-center text-sm text-ink"
          >{transpose > 0 ? `+${transpose}` : transpose}</span
        >
        <button
          type="button"
          class="grid h-9 w-8 place-items-center rounded-input text-ink-2 hover:bg-surface-2 disabled:opacity-40"
          disabled={transpose >= TRANSPOSE_RANGE}
          onclick={() => setTranspose(transpose + 1)}
          title={t("player.up")}><IconPlus size={16} /></button
        >
      </div>
    </div>
    <p class="tabular ml-auto text-xs text-ink-muted">
      {t("chart.summary", {
        chords: flat.length,
        bars: Math.round((totalBeats / chart.time_signature[0]) * 10) / 10,
        key: chart.key ? transposeSymbol(chart.key, transpose) : "–",
      })}
    </p>
  </section>

  {#if cs.error}
    <p class="mb-4 rounded-card bg-btn-danger-bg px-4 py-2 text-sm text-btn-danger-fg">
      ✕ {cs.error}
    </p>
  {/if}

  <div class="flex items-start gap-5">
    <article
      class="min-w-0 flex-1 rounded-card border border-border bg-surface-0 px-6 py-5 shadow-card"
      aria-label={t("chart.title")}
    >
      {#each chart.sections as section, si (si)}
        <section class="mb-6 last:mb-0">
          {#if section.name}
            <h2 class="mb-2 text-sm font-semibold tracking-wide text-ink-2 uppercase">
              {section.name}
            </h2>
          {:else if si > 0}
            <hr class="mb-4 border-border" />
          {/if}
          {#each section.lines as line, li (li)}
            <div class="chart-line mb-3 text-base">
              {#if line.chords.length}
                <div class="relative h-8">
                  {#each line.chords as c, ci (ci)}
                    {@const fi = flatIndex(si, li, ci)}
                    {@const a = cs.analysis[fi]}
                    {@const active = fi === current}
                    {@const selected =
                      cs.selected?.section === si &&
                      cs.selected.line === li &&
                      cs.selected.chord === ci}
                    <!-- Positioned in the line's monospace `ch` units, so it sits over its syllable. -->
                    <span class="absolute top-0" style="left: {c.char_offset}ch">
                      <button
                        type="button"
                        data-flat={fi}
                        class="chord relative inline-flex h-7 items-center gap-1 overflow-hidden rounded-pill border px-2 text-sm font-semibold whitespace-nowrap text-ink transition-transform duration-fast ease-out
                        {c.unknown ? 'border-warning bg-chip-warning-bg text-chip-warning-fg' : ''}
                        {active ? 'is-active scale-110' : ''} {selected ? 'is-selected' : ''}"
                        style={settings.functionColors && !c.unknown
                          ? functionStyle(a?.function ?? null, a?.relation ?? null)
                          : "--fn: transparent; border-color: var(--border);"}
                        onclick={() => (cs.selected = { section: si, line: li, chord: ci })}
                        title={c.unknown ? t("chart.unknown") : `${c.beats} ${unitName}`}
                      >
                        {c.unknown ? "?" : ""}{c.unknown
                          ? c.symbol
                          : transposeSymbol(c.symbol, transpose)}
                        {#if a?.degree && !c.unknown}<span class="font-normal text-ink-2"
                            >· {a.degree}</span
                          >{/if}
                      </button>
                    </span>
                  {/each}
                </div>
              {/if}
              {#if line.lyrics}
                <input
                  class="lyrics block w-full rounded-input border border-transparent bg-transparent text-base text-ink hover:border-border focus:border-input-border"
                  value={line.lyrics}
                  onchange={(e) => cs.setLyrics(si, li, e.currentTarget.value)}
                  aria-label={t("chart.lyrics")}
                />
              {/if}
            </div>
          {/each}
        </section>
      {/each}
    </article>

    {#if cs.showOriginal && cs.originals.length}
      <aside
        class="sticky top-0 max-h-[80vh] w-[38%] shrink-0 overflow-y-auto rounded-card border border-border bg-surface-0 shadow-card"
        aria-label={t("chart.original")}
      >
        {#each cs.originals as src, i (i)}<img
            {src}
            alt=""
            class="block w-full border-b border-border last:border-b-0"
          />{/each}
      </aside>
    {/if}
  </div>

  {#if cs.selected && sel}
    {@const ref = cs.selected}
    <div
      class="sticky bottom-3 z-10 mx-auto mt-4 flex w-fit items-center gap-3 rounded-card border border-border bg-card-bg px-4 py-2.5 shadow-card"
      role="toolbar"
      aria-label={t("chart.editChord")}
    >
      <input
        class="h-9 w-28 rounded-input border border-input-border bg-input-bg px-2 text-sm font-semibold text-ink"
        bind:value={symbolDraft}
        onkeydown={(e) => e.key === "Enter" && cs.setSymbol(ref, symbolDraft)}
        onblur={() => symbolDraft !== sel.symbol && cs.setSymbol(ref, symbolDraft)}
        aria-label={t("chart.symbol")}
      />
      <div class="flex items-center gap-1 text-sm text-ink-2">
        <button
          type="button"
          class="grid h-9 w-8 place-items-center rounded-input hover:bg-surface-2"
          onclick={() => cs.setBeats(ref, sel.beats - 1)}
          title={t("chart.shorter")}><IconMinus size={16} /></button
        >
        <span class="tabular w-20 text-center">{sel.beats} {unitName}</span>
        <button
          type="button"
          class="grid h-9 w-8 place-items-center rounded-input hover:bg-surface-2"
          onclick={() => cs.setBeats(ref, sel.beats + 1)}
          title={t("chart.longer")}><IconPlus size={16} /></button
        >
      </div>
      <Button variant="ghost" onclick={() => cs.insertAfter(ref)}>{t("chart.insertAfter")}</Button>
      <Button variant="danger" onclick={() => cs.removeChord(ref)}><IconTrash size={16} /></Button>
      <Button variant="ghost" onclick={() => (cs.selected = null)}>{t("chart.done")}</Button>
    </div>
  {/if}
{/if}

<style>
  .chart-line {
    font-family: ui-monospace, "Cascadia Mono", "SF Mono", Menlo, Consolas, monospace;
  }
  .chord {
    isolation: isolate;
    border-color: var(--fn);
    font-family: "Inter Variable", Inter, system-ui, sans-serif;
  }
  .chord::before {
    content: "";
    position: absolute;
    inset: 0;
    background: var(--fn);
    opacity: var(--fn-highlight-opacity);
    z-index: -1;
  }
  .chord.is-active {
    box-shadow:
      0 0 0 2px var(--surface-0),
      0 0 0 4px var(--brand);
  }
  .chord.is-selected {
    outline: 2px solid var(--focus-ring);
    outline-offset: 2px;
  }
  .lyrics {
    font-family: inherit;
    white-space: pre;
  }
</style>
