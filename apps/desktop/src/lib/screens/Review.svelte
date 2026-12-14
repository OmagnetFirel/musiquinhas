<script lang="ts">
  import IconArrowUp from "@tabler/icons-svelte/icons/arrow-up";
  import IconArrowDown from "@tabler/icons-svelte/icons/arrow-down";
  import IconTrash from "@tabler/icons-svelte/icons/trash";
  import IconPlus from "@tabler/icons-svelte/icons/plus";
  import IconArrowBackUp from "@tabler/icons-svelte/icons/arrow-back-up";
  import IconPlayerPlay from "@tabler/icons-svelte/icons/player-play";
  import { tick as domTick } from "svelte";
  import Button from "../components/Button.svelte";
  import { t } from "../i18n";
  import { library } from "../library.svelte";
  import { player } from "../player.svelte";
  import { review } from "../review.svelte";
  import type { Accidental, Duration } from "../review/mei";
  import { router } from "../router.svelte";

  const SCALE = 40;
  let engraving: HTMLDivElement | undefined = $state();
  let originalBox: HTMLDivElement | undefined = $state();

  // Render to the available width.
  $effect(() => {
    if (!engraving) return;
    let last = 0;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const ro = new ResizeObserver(([e]) => {
      const w = Math.floor(e?.contentRect.width ?? 0);
      if (w < 200 || Math.abs(w - last) < 40) return;
      last = w;
      clearTimeout(timer);
      timer = setTimeout(() => void review.render(Math.round((w * 100) / SCALE)), 120);
    });
    ro.observe(engraving);
    return () => {
      ro.disconnect();
      clearTimeout(timer);
    };
  });

  // Mark the selected element after each render.
  $effect(() => {
    const id = review.selected;
    void review.pages;
    void domTick().then(() => {
      engraving
        ?.querySelectorAll(".is-selected")
        .forEach((el) => el.classList.remove("is-selected"));
      if (id)
        engraving?.querySelector(`[data-id="${CSS.escape(id)}"]`)?.classList.add("is-selected");
    });
  });

  function onClick(e: MouseEvent): void {
    const el = (e.target as Element | null)?.closest("g.note, g.rest");
    review.select(el?.getAttribute("data-id") ?? null);
  }

  const METERS = ["2/4", "3/4", "4/4", "5/4", "2/2", "3/8", "6/8", "9/8", "12/8"];

  /** Quarter-note count in PT-BR decimal notation ("6,5"). */
  function fmtBeats(q: number): string {
    return String(Math.round(q * 100) / 100).replace(".", ",");
  }

  /** Selects a measure's first note and scrolls it into view. */
  function jumpTo(id: string | null): void {
    if (!id) return;
    review.select(id);
    void domTick().then(() =>
      engraving
        ?.querySelector(`[data-id="${CSS.escape(id)}"]`)
        ?.scrollIntoView({ block: "center", behavior: "smooth" }),
    );
  }

  const DURATIONS: { dur: Duration; dots?: number; label: string; key: string }[] = [
    { dur: "1", label: "𝅝", key: "1" },
    { dur: "2", label: "𝅗𝅥", key: "2" },
    { dur: "4", label: "♩", key: "3" },
    { dur: "8", label: "♪", key: "4" },
    { dur: "16", label: "𝅘𝅥𝅯", key: "5" },
    { dur: "32", label: "𝅘𝅥𝅰", key: "6" },
  ];
  const ACCIDENTALS: { a: Accidental | null; label: string; title: string }[] = [
    { a: "f", label: "♭", title: "Bemol" },
    { a: "n", label: "♮", title: "Bequadro" },
    { a: "s", label: "♯", title: "Sustenido" },
    { a: null, label: "–", title: "Sem acidente escrito" },
  ];
  const NAMES: Record<string, string> = {
    c: "Dó",
    d: "Ré",
    e: "Mi",
    f: "Fá",
    g: "Sol",
    a: "Lá",
    b: "Si",
  };
  const ACC_SIGN: Record<string, string> = { s: "♯", f: "♭", n: "♮", ss: "𝄪", ff: "𝄫" };
  const DUR_NAME: Record<string, string> = {
    "1": "semibreve",
    "2": "mínima",
    "4": "semínima",
    "8": "colcheia",
    "16": "semicolcheia",
    "32": "fusa",
  };

  const describe = $derived.by(() => {
    const i = review.info;
    if (!i) return t("review.selectHint");
    const dur = i.dur ? `${DUR_NAME[i.dur] ?? i.dur}${i.dots ? " pontuada" : ""}` : "";
    if (i.kind === "rest") return `Pausa · ${dur}`;
    return `${NAMES[i.pname ?? "c"]}${i.accid ? ACC_SIGN[i.accid] : ""}${i.oct} · ${dur}${i.inChord ? " · acorde" : ""}`;
  });

  function onKey(e: KeyboardEvent): void {
    if (router.current !== "review") return;
    const target = e.target as HTMLElement | null;
    if (target?.closest("input, select, textarea")) return;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
      e.preventDefault();
      void review.undoLast();
      return;
    }
    if (!review.selected) return;
    const d = DURATIONS.find((x) => x.key === e.key);
    if (d) return void review.setDuration(d.dur, d.dots);
    switch (e.key) {
      case "ArrowUp":
        e.preventDefault();
        return void review.stepPitch(e.shiftKey ? 7 : 1);
      case "ArrowDown":
        e.preventDefault();
        return void review.stepPitch(e.shiftKey ? -7 : -1);
      case "Delete":
      case "Backspace":
        e.preventDefault();
        return void review.remove();
      case "Insert":
      case "n":
        return void review.insert();
      case "Escape":
        return review.select(null);
    }
  }

  async function markReviewed(): Promise<void> {
    await review.save(true);
    await library.refresh();
  }

  async function play(): Promise<void> {
    if (!review.score) return;
    if (review.dirty) await review.save(false);
    router.go("player");
    await player.open(review.score.id, true);
  }

  // Show the cropped region on the original page.
  const region = $derived(review.score?.origin?.region ?? null);
  $effect(() => {
    if (!region || !originalBox || !review.originals.length) return;
    void domTick().then(() => {
      const img = originalBox?.querySelector("img");
      if (img && originalBox) originalBox.scrollTop = img.clientHeight * region[1] - 40;
    });
  });

  const toolBtn =
    "grid h-9 min-w-9 place-items-center rounded-input border border-border bg-btn-secondary-bg px-2 text-base text-ink transition-colors duration-fast ease-out hover:bg-surface-2 disabled:opacity-40";
</script>

<svelte:window onkeydown={onKey} />

{#if !review.score}
  <header class="mb-8">
    <h1 class="text-2xl text-ink">{t("nav.review")}</h1>
    <p class="mt-1 text-sm text-ink-2">{t("screens.review")}</p>
  </header>
  <p
    class="rounded-card border border-border bg-card-bg px-6 py-12 text-center text-sm text-ink-2 shadow-card"
  >
    {review.error ?? t("review.empty")}
  </p>
{:else}
  <header class="mb-4 flex items-end justify-between gap-4">
    <div class="min-w-0 flex-1">
      <input
        class="w-full truncate rounded-input border border-transparent bg-transparent font-display text-2xl font-semibold text-ink hover:border-border focus:border-input-border focus:bg-input-bg"
        bind:value={review.title}
        oninput={() => (review.dirty = true)}
        aria-label={t("review.titleLabel")}
      />
      <p class="mt-1 text-sm text-ink-2">
        {#if review.score.reviewStatus === "reviewed"}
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
        <span class="ml-2">{t("review.hint")}</span>
      </p>
    </div>
    <div class="flex shrink-0 items-center gap-2">
      <Button variant="secondary" onclick={play} disabled={review.saving}>
        <IconPlayerPlay size={18} stroke={1.75} />
        {t("review.play")}
      </Button>
      <Button variant="primary" onclick={markReviewed} disabled={review.saving}>
        {review.score.reviewStatus === "reviewed" && !review.dirty
          ? t("review.saved")
          : t("review.markReviewed")}
      </Button>
    </div>
  </header>

  <!-- Toolbar -->
  <section
    class="sticky top-0 z-10 mb-4 flex flex-wrap items-center gap-x-5 gap-y-2 rounded-card border border-border bg-card-bg px-4 py-2.5 shadow-card"
    aria-label={t("review.tools")}
  >
    <span class="min-w-40 text-sm font-medium text-ink" aria-live="polite">{describe}</span>
    <div class="flex items-center gap-1" aria-label={t("review.pitch")}>
      <button
        type="button"
        class={toolBtn}
        disabled={review.info?.kind !== "note"}
        title="Subir (↑)"
        onclick={() => review.stepPitch(1)}
      >
        <IconArrowUp size={16} />
      </button>
      <button
        type="button"
        class={toolBtn}
        disabled={review.info?.kind !== "note"}
        title="Descer (↓)"
        onclick={() => review.stepPitch(-1)}
      >
        <IconArrowDown size={16} />
      </button>
    </div>
    <div class="flex items-center gap-1" aria-label={t("review.duration")}>
      {#each DURATIONS as d (d.dur)}
        <button
          type="button"
          class="{toolBtn} {review.info?.dur === d.dur
            ? 'border-transparent bg-nav-active-bg text-nav-active-fg'
            : ''}"
          disabled={!review.info}
          title="{DUR_NAME[d.dur]} ({d.key})"
          onclick={() => review.setDuration(d.dur, 0)}>{d.label}</button
        >
      {/each}
      <button
        type="button"
        class="{toolBtn} {review.info?.dots
          ? 'border-transparent bg-nav-active-bg text-nav-active-fg'
          : ''}"
        disabled={!review.info?.dur}
        title={t("review.dot")}
        onclick={() =>
          review.info?.dur && review.setDuration(review.info.dur, review.info.dots ? 0 : 1)}
        >·</button
      >
    </div>
    <div class="flex items-center gap-1" aria-label={t("review.accidental")}>
      {#each ACCIDENTALS as a (a.label)}
        <button
          type="button"
          class="{toolBtn} {review.info?.kind === 'note' && review.info.accid === a.a
            ? 'border-transparent bg-nav-active-bg text-nav-active-fg'
            : ''}"
          disabled={review.info?.kind !== "note"}
          title={a.title}
          onclick={() => review.setAccidental(a.a)}>{a.label}</button
        >
      {/each}
    </div>
    <div class="flex items-center gap-1">
      <button
        type="button"
        class={toolBtn}
        disabled={!review.info}
        title={t("review.insert")}
        onclick={() => review.insert()}
      >
        <IconPlus size={16} />
      </button>
      <button
        type="button"
        class={toolBtn}
        disabled={review.info?.kind !== "note"}
        title={t("review.delete")}
        onclick={() => review.remove()}
      >
        <IconTrash size={16} />
      </button>
      <button
        type="button"
        class={toolBtn}
        disabled={!review.canUndo}
        title={t("review.undo")}
        onclick={() => review.undoLast()}
      >
        <IconArrowBackUp size={16} />
      </button>
    </div>
    <label class="flex items-center gap-2 text-sm text-ink-2">
      ♩ =
      <input
        type="number"
        min="10"
        max="400"
        class="tabular h-9 w-20 rounded-input border border-input-border bg-input-bg px-2 text-ink"
        value={review.tempo ?? ""}
        placeholder="–"
        onchange={(e) => review.setTempo(Number(e.currentTarget.value))}
        aria-label={t("review.tempo")}
      />
    </label>
  </section>

  <!-- Whole-score fixes: OMR misses compound meters and reads their "8" as a clef mark. -->
  <section
    class="mb-4 flex flex-wrap items-center gap-x-5 gap-y-2 rounded-card border border-border bg-card-bg px-4 py-2.5 text-sm shadow-card"
    aria-label={t("review.scoreFixes")}
  >
    <label class="flex items-center gap-2 text-ink-2">
      {t("review.meter")}
      <select
        class="h-9 rounded-input border border-input-border bg-input-bg px-2 text-ink"
        value={review.meter ? review.meter.join("/") : ""}
        onchange={(e) => {
          const [c, u] = e.currentTarget.value.split("/").map(Number);
          if (c && u) void review.setMeter(c, u);
        }}
      >
        {#if !review.meter}<option value="">{t("review.meterMissing")}</option>{/if}
        {#each METERS as m (m)}
          <option value={m}>{m}</option>
        {/each}
        {#if review.meter && !METERS.includes(review.meter.join("/"))}
          <option value={review.meter.join("/")}>{review.meter.join("/")}</option>
        {/if}
      </select>
    </label>
    {#if review.clefOctave !== 0}
      <span class="flex items-center gap-2 text-ink-2">
        {review.clefOctave < 0 ? t("review.clefBelow") : t("review.clefAbove")}
        <Button variant="secondary" onclick={() => review.clearClefOctave()}>
          {t("review.clefClear")}
        </Button>
      </span>
    {/if}
    {#if review.meter}
      {#if review.issues.length}
        <span class="flex flex-wrap items-center gap-1.5 text-ink-2" aria-live="polite">
          <span class="text-chip-warning-fg">
            ~ {t("review.issues", { n: review.issues.length, meter: review.meter.join("/") })}
          </span>
          {#each review.issues.slice(0, 24) as issue (issue.n)}
            <button
              type="button"
              class="tabular rounded-pill bg-chip-warning-bg px-2 py-0.5 text-xs font-medium text-chip-warning-fg hover:brightness-95"
              title={t("review.issueHint", {
                n: issue.n,
                got: fmtBeats(issue.quarters),
                want: fmtBeats(issue.expected),
              })}
              onclick={() => jumpTo(issue.firstId)}>{issue.n}</button
            >
          {/each}
        </span>
      {:else}
        <span class="text-chip-good-fg">✓ {t("review.noIssues")}</span>
      {/if}
    {/if}
  </section>

  {#if review.error}
    <p class="mb-4 rounded-card bg-btn-danger-bg px-4 py-2 text-sm text-btn-danger-fg">
      ✕ {review.error}
    </p>
  {/if}

  <div class="grid grid-cols-2 items-start gap-5">
    <section aria-label={t("review.original")}>
      <h2 class="mb-2 text-sm font-medium text-ink-2">{t("review.original")}</h2>
      <div
        bind:this={originalBox}
        class="max-h-[75vh] overflow-y-auto rounded-card border border-border bg-surface-0 shadow-card"
      >
        {#if !review.originals.length}
          <div class="aspect-[1/1.41] w-full animate-pulse bg-surface-1"></div>
        {/if}
        {#each review.originals as src, i (i)}
          <div class="relative border-b border-border last:border-b-0">
            <img {src} alt={t("pdf.pageN", { n: i + 1 })} class="block w-full" />
            {#if region}
              <div
                class="pointer-events-none absolute rounded-input border-2 border-brand"
                style="left: {region[0] * 100}%; top: {region[1] * 100}%; width: {region[2] *
                  100}%; height: {region[3] * 100}%"
              ></div>
            {/if}
          </div>
        {/each}
      </div>
    </section>

    <section aria-label={t("review.recognized")}>
      <h2 class="mb-2 text-sm font-medium text-ink-2">{t("review.recognized")}</h2>
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div
        bind:this={engraving}
        class="review-score max-h-[75vh] overflow-y-auto rounded-card border border-border bg-surface-0 p-2 shadow-card"
        onclick={onClick}
      >
        {#each review.pages as svg, i (i)}
          {#if svg}
            <!-- eslint-disable-next-line svelte/no-at-html-tags -->
            {@html svg}
          {:else}
            <div class="h-96 animate-pulse rounded-card bg-surface-1"></div>
          {/if}
        {/each}
      </div>
    </section>
  </div>
{/if}

<style>
  .review-score :global(svg) {
    display: block;
    width: 100%;
    height: auto;
    color: var(--ink);
    fill: currentColor;
  }
  .review-score :global(g.note),
  .review-score :global(g.rest) {
    cursor: pointer;
  }
  .review-score :global(g.note:hover),
  .review-score :global(g.rest:hover) {
    color: var(--ink-2);
  }
  .review-score :global(g.is-selected) {
    color: var(--brand);
  }
</style>
