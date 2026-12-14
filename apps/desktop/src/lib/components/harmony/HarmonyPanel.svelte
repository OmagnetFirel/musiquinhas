<script lang="ts">
  /**
   * Chords panel of the player: pick where the chords come from (score, created from the
   * melody, reharmonized), the style, density, key and suggestion; follow the chords along
   * the music, read why each one was chosen and see how to play it (docs/adr/0024).
   */
  import { untrack } from "svelte";
  import IconChevronDown from "@tabler/icons-svelte/icons/chevron-down";
  import Toggle from "../Toggle.svelte";
  import ChordDiagram from "../instruments/ChordDiagram.svelte";
  import { harmony, KEYS, type HarmonySource } from "../../harmony.svelte";
  import { player } from "../../player.svelte";
  import { eventAt, functionStyle, transposeSymbol } from "../../music/chords";
  import { explain } from "../../harmony/why";
  import { t, type MessageKey } from "../../i18n";
  import type { ChordDiagram as Diagram, HarmonyDensity, HarmonyStyle, LeftHand } from "../../ipc";

  const SOURCES: HarmonySource[] = ["score", "create", "reharm"];
  const STYLES: HarmonyStyle[] = ["simple", "popular", "jazz"];
  const DENSITIES: HarmonyDensity[] = ["bar", "half", "beat"];
  const LEFT: LeftHand[] = ["bass", "bass_fifth", "octave"];

  let open = $state(true);
  let strip: HTMLDivElement | undefined = $state();
  const chips: HTMLButtonElement[] = [];

  const reducedMotion =
    typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  // Follow the open score (new score → new chords; lead-sheet chords arriving → use them).
  $effect(() => {
    const id = player.score?.id ?? null;
    const ready = !!player.song && !!player.timeline;
    const n = player.harmony.length;
    untrack(() => void harmony.sync(id, ready, n));
  });
  // Shapes follow the transposition (they show what sounds).
  $effect(() => {
    void player.transpose;
    untrack(() => void harmony.refreshShapes());
  });

  const chords = $derived(harmony.chords);
  const current = $derived(eventAt(chords, player.tick));
  const focus = $derived(
    !player.playing && harmony.picked !== null ? harmony.picked : Math.max(0, current),
  );
  const focused = $derived(chords[focus]);
  const following = $derived(chords[focus + 1]);
  const why = $derived(explain(focused?.why, player.transpose));
  const diagram = $derived(harmony.diagrams[focus] ?? null);
  const range = $derived(keyboardRange(harmony.diagrams));
  const sym = (s: string) => transposeSymbol(s, player.transpose);
  const keyLine = $derived(
    harmony.keys
      .map((k, i) =>
        i === 0
          ? t("harmony.keyDetected", { key: sym(k.key) })
          : t("harmony.keyChange", { key: sym(k.key), measure: measureOf(k.tick) }),
      )
      .join(", "),
  );

  // Keep the sounding chord visible in the strip while playing.
  $effect(() => {
    const i = current;
    if (!player.playing || i < 0) return;
    untrack(() => {
      const el = chips[i];
      if (!el || !strip) return;
      const left = el.offsetLeft - strip.clientWidth / 2 + el.clientWidth / 2;
      strip.scrollTo({ left, behavior: reducedMotion ? "auto" : "smooth" });
    });
  });

  function measureOf(tick: number): number {
    const ms = player.timeline?.measures ?? [];
    const q = tick / player.ppq;
    return Math.max(1, ms.findLastIndex((m) => m.q <= q + 1e-6) + 1);
  }

  /** One octave-aligned range for every diagram, so the hands visibly travel. */
  function keyboardRange(ds: (Diagram | null)[]): [number, number] {
    let lo = 128;
    let hi = -1;
    for (const d of ds) {
      if (d?.kind !== "keyboard") continue;
      for (const n of d.notes) {
        lo = Math.min(lo, n.midi);
        hi = Math.max(hi, n.midi);
      }
    }
    if (hi < 0) return [48, 83];
    return [Math.floor(lo / 12) * 12, Math.floor(hi / 12) * 12 + 11];
  }

  function pick(i: number): void {
    harmony.picked = i;
    const c = chords[i];
    if (c) void player.seek(c.tick);
  }

  const disabledSource = (s: HarmonySource) =>
    (s === "score" || s === "reharm") && !player.harmony.length;
</script>

<section
  class="mb-5 rounded-card border border-border bg-card-bg shadow-card"
  aria-label={t("harmony.title")}
>
  <header class="flex flex-wrap items-center gap-x-4 gap-y-2 px-4 py-3">
    <button
      type="button"
      class="flex items-center gap-2 text-lg text-ink"
      aria-expanded={open}
      onclick={() => (open = !open)}
    >
      <IconChevronDown
        size={18}
        class="text-ink-muted transition-transform duration-fast {open ? '' : '-rotate-90'}"
      />
      {t("harmony.title")}
    </button>
    {#if keyLine}<span class="text-sm text-ink-2">{keyLine}</span>{/if}
    <div
      class="ml-auto flex flex-wrap items-center gap-1.5"
      role="group"
      aria-label={t("harmony.source")}
    >
      {#each SOURCES as s (s)}
        <Toggle
          pressed={harmony.source === s}
          disabled={disabledSource(s)}
          title={s !== "create" && disabledSource(s) ? t("harmony.noScoreChords") : undefined}
          onclick={() => harmony.setSource(s)}
        >
          {t(`harmony.sources.${s}` as MessageKey)}
        </Toggle>
      {/each}
    </div>
  </header>

  {#if open}
    <div class="border-t border-border px-4 py-3">
      {#if harmony.source !== "score"}
        <div class="mb-3 flex flex-wrap items-end gap-x-6 gap-y-3">
          {#if harmony.source === "create"}
            <div>
              <span class="mb-1 block text-xs text-ink-muted">{t("harmony.style")}</span>
              <div class="flex gap-1.5" role="group" aria-label={t("harmony.style")}>
                {#each STYLES as s (s)}
                  <Toggle
                    pressed={harmony.style === s}
                    title={t(`harmony.styleHints.${s}` as MessageKey)}
                    onclick={() => harmony.setStyle(s)}
                  >
                    {t(`harmony.styles.${s}` as MessageKey)}
                  </Toggle>
                {/each}
              </div>
            </div>
            <div>
              <span class="mb-1 block text-xs text-ink-muted">{t("harmony.density")}</span>
              <div class="flex gap-1.5" role="group" aria-label={t("harmony.density")}>
                {#each DENSITIES as d (d)}
                  <Toggle pressed={harmony.density === d} onclick={() => harmony.setDensity(d)}>
                    {t(`harmony.densities.${d}` as MessageKey)}
                  </Toggle>
                {/each}
              </div>
            </div>
          {/if}
          <label class="block">
            <span class="mb-1 block text-xs text-ink-muted">{t("harmony.key")}</span>
            <select
              class="h-9 rounded-input border border-input-border bg-input-bg px-2 text-sm text-ink"
              value={harmony.key}
              onchange={(e) => harmony.setKey(e.currentTarget.value)}
            >
              <option value="auto">{t("harmony.keyAuto")}</option>
              {#each KEYS as k (k)}<option value={k}>{k}</option>{/each}
            </select>
          </label>
          {#if harmony.suggestions.length > 1}
            <div>
              <span class="mb-1 block text-xs text-ink-muted">{t("harmony.suggestions")}</span>
              <div class="flex gap-1.5" role="group" aria-label={t("harmony.suggestions")}>
                {#each [...harmony.suggestions.keys()] as i (i)}
                  <Toggle pressed={harmony.selected === i} onclick={() => harmony.select(i)}>
                    {i + 1}
                  </Toggle>
                {/each}
              </div>
            </div>
          {/if}
          <p class="tabular ml-auto text-xs text-ink-muted" title={t("harmony.elapsedHint")}>
            {#if harmony.busy}
              {t("harmony.generating")}
            {:else if harmony.micros !== null}
              {t("harmony.elapsed", { ms: (harmony.micros / 1000).toFixed(1) })}
            {/if}
          </p>
        </div>
        {#if harmony.source === "create"}
          <p class="mb-3 text-xs text-ink-muted">
            {t(`harmony.styleHints.${harmony.style}` as MessageKey)}
          </p>
        {/if}
      {/if}

      {#if harmony.error}
        <p class="mb-3 rounded-card bg-btn-danger-bg px-3 py-2 text-sm text-btn-danger-fg">
          ✕ {t("harmony.error", { message: harmony.error })}
        </p>
      {/if}

      {#if !chords.length}
        <p class="text-sm text-ink-muted">
          {harmony.busy ? t("harmony.generating") : t("harmony.empty")}
        </p>
      {:else}
        <!-- Chord strip -->
        <div
          bind:this={strip}
          class="strip mb-4 flex gap-2 overflow-x-auto p-1.5 pb-2.5"
          role="group"
          aria-label={t("harmony.strip")}
        >
          {#each chords as c, i (i)}
            <button
              type="button"
              aria-current={i === current ? "true" : undefined}
              bind:this={chips[i]}
              class="chord relative flex shrink-0 flex-col items-start rounded-input border px-2.5 py-1 text-left
                {i === current ? 'is-active' : ''} {i === focus ? 'is-focus' : ''}"
              style={functionStyle(c.why?.function ?? null, c.why?.relation ?? null)}
              onclick={() => pick(i)}
            >
              <span class="text-sm font-semibold text-ink">{sym(c.symbol)}</span>
              <span class="tabular text-[11px] text-ink-muted">
                {c.why?.degree && c.why.degree !== "?" ? `${c.why.degree} · ` : ""}{t(
                  "harmony.measure",
                  { n: measureOf(c.tick) },
                )}
              </span>
            </button>
          {/each}
        </div>

        <div class="grid gap-5 lg:grid-cols-[minmax(0,1fr)_minmax(16rem,22rem)]">
          <!-- How to play -->
          <div class="min-w-0">
            <div class="mb-2 flex flex-wrap items-baseline gap-x-4 gap-y-1">
              <h3 class="text-sm font-medium text-ink-2">{t("harmony.hands")}</h3>
              <span class="text-2xl font-semibold text-ink"
                >{focused ? sym(focused.symbol) : ""}</span
              >
              {#if following}
                <span class="text-sm text-ink-muted">
                  {t("harmony.next")}:
                  <span class="font-medium text-ink-2">{sym(following.symbol)}</span>
                </span>
              {/if}
              <span class="ml-auto flex items-center gap-2">
                <select
                  class="h-8 rounded-input border border-input-border bg-input-bg px-2 text-sm text-ink"
                  value={harmony.instrument}
                  aria-label={t("harmony.instrument")}
                  onchange={(e) => {
                    harmony.instrument = e.currentTarget.value;
                    void harmony.refreshShapes();
                  }}
                >
                  <option value="piano">{t("harmony.instruments.piano")}</option>
                </select>
                <select
                  class="h-8 rounded-input border border-input-border bg-input-bg px-2 text-sm text-ink"
                  value={harmony.leftHand}
                  aria-label={t("harmony.leftHand")}
                  onchange={(e) => harmony.setLeftHand(e.currentTarget.value as LeftHand)}
                >
                  {#each LEFT as l (l)}
                    <option value={l}
                      >{t("harmony.leftHand")}: {t(`harmony.leftHands.${l}` as MessageKey)}</option
                    >
                  {/each}
                </select>
              </span>
            </div>
            {#if diagram && focused}
              <ChordDiagram
                {diagram}
                {range}
                label={t("harmony.keyboard", { chord: sym(focused.symbol) })}
              />
            {/if}
            <p class="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-ink-muted">
              <span class="flex items-center gap-1.5">
                <span class="h-3 w-3 rounded-full" style="background: var(--accent-brass)"></span>
                {t("harmony.left")}
              </span>
              <span class="flex items-center gap-1.5">
                <span class="h-3 w-3 rounded-full" style="background: var(--brand)"></span>
                {t("harmony.right")}
              </span>
              <span>{t("harmony.fingers")}</span>
            </p>
          </div>

          <!-- Why -->
          <div class="rounded-card bg-surface-1 p-3 text-sm" aria-live="polite">
            <h3 class="mb-2 font-medium text-ink">{t("harmony.why")}</h3>
            {#if why.degree}<p class="font-semibold text-ink">{why.degree}</p>{/if}
            {#if why.function}<p class="text-ink-2">{why.function}</p>{/if}
            {#if why.relation && focused?.why?.relation !== "diatonic"}
              <p class="text-ink-2">{why.relation}</p>
            {/if}
            {#if why.substitution}<p class="mt-2 text-ink">{why.substitution}</p>{/if}
            {#if why.motion}<p class="mt-2 text-ink-2">{why.motion}</p>{/if}
            {#if why.support.length}
              <p class="mt-2 text-xs text-ink-muted">{t("harmony.support")}</p>
              <ul class="mt-1 flex flex-wrap gap-1.5">
                {#each why.support as s (s.name + s.role)}
                  <li class="rounded-pill bg-surface-2 px-2 py-0.5 text-xs text-ink-2">
                    <span class="font-semibold text-ink">{s.name}</span>
                    {s.role} · {s.pct}%
                  </li>
                {/each}
              </ul>
            {/if}
            {#if why.fit}<p class="mt-2 text-xs text-ink-muted">{why.fit}</p>{/if}
          </div>
        </div>
      {/if}
    </div>
  {/if}
</section>

<style>
  .chord {
    isolation: isolate;
    border-color: var(--fn);
  }
  .chord::before {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background: var(--fn);
    opacity: var(--fn-highlight-opacity);
    z-index: -1;
  }
  .chord.is-active {
    box-shadow:
      0 0 0 2px var(--surface-0),
      0 0 0 4px var(--brand);
  }
  .chord.is-focus:not(.is-active) {
    outline: 2px solid var(--focus-ring);
    outline-offset: 2px;
  }
  .strip {
    scrollbar-width: thin;
  }
</style>
