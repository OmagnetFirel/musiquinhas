<script lang="ts">
  import IconUpload from "@tabler/icons-svelte/icons/upload";
  import IconFileTypePdf from "@tabler/icons-svelte/icons/file-type-pdf";
  import { open } from "@tauri-apps/plugin-dialog";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import Button from "../components/Button.svelte";
  import Notice from "../components/Notice.svelte";
  import OmrModuleCard from "../components/OmrModuleCard.svelte";
  import PagePicker from "../components/PagePicker.svelte";
  import RegionCropper from "../components/RegionCropper.svelte";
  import { t } from "../i18n";
  import { api, hasBackend, type PdfKind } from "../ipc";
  import { IMPORT_EXTENSIONS, library } from "../library.svelte";
  import { OMR_STEP_LABEL, STAGE_LABEL, omr, type Region } from "../omr.svelte";
  import { player } from "../player.svelte";
  import { review } from "../review.svelte";
  import { chartStore } from "../chart.svelte";
  import { router } from "../router.svelte";

  let dragging = $state(false);
  let page = $state<number | null>(null);
  let pageImage = $state<string | null>(null);
  let region = $state<Region | null>(null);

  $effect(() => {
    void omr.init();
  });

  const fileName = $derived(omr.path?.split(/[\\/]/).pop() ?? "");
  const running = $derived(omr.progress !== null);

  async function openPlayer(id: string | null): Promise<void> {
    if (!id) return;
    router.go("player");
    await player.open(id);
  }

  async function handlePaths(paths: string[]): Promise<void> {
    const pdf = paths.find((p) => p.toLowerCase().endsWith(".pdf"));
    if (pdf) {
      page = null;
      pageImage = null;
      region = null;
      await omr.inspect(pdf);
      return;
    }
    const xml = paths.filter((x) =>
      IMPORT_EXTENSIONS.includes(x.split(".").pop()?.toLowerCase() ?? ""),
    );
    if (xml.length) await openPlayer(await library.importPaths(xml));
    else library.message = { kind: "warning", text: t("import.unsupported") };
  }

  async function choose(): Promise<void> {
    const picked = await open({
      multiple: true,
      directory: false,
      filters: [
        { name: t("import.filterAll"), extensions: ["pdf", ...IMPORT_EXTENSIONS] },
        { name: "PDF", extensions: ["pdf"] },
        { name: "MusicXML", extensions: IMPORT_EXTENSIONS },
      ],
    });
    if (picked) await handlePaths(Array.isArray(picked) ? picked : [picked]);
  }

  // Native drag & drop gives real file paths (the webview's HTML5 drop does not).
  $effect(() => {
    if (!hasBackend()) return;
    const unlisten = getCurrentWebview().onDragDropEvent((e) => {
      const p = e.payload;
      if (p.type === "enter" || p.type === "over") dragging = true;
      else if (p.type === "leave") dragging = false;
      else if (p.type === "drop") {
        dragging = false;
        void handlePaths(p.paths);
      }
    });
    return () => void unlisten.then((f) => f());
  });

  async function selectPage(p: number): Promise<void> {
    if (!omr.path) return;
    page = p;
    region = null;
    pageImage = null;
    pageImage = await api.pdfPageImage(omr.path, p, 1100);
  }

  function convert(): void {
    const whole = omr.kind === "score";
    void omr.start(whole ? null : page, whole ? null : region, async (id, duplicate, kind) => {
      if (duplicate) library.message = { kind: "warning", text: t("pdf.duplicate") };
      await library.refresh();
      if (kind === "chart") {
        router.go("chart");
        await chartStore.open(id);
      } else {
        router.go("review");
        await review.open(id);
      }
    });
  }

  const kinds: { id: PdfKind; label: string }[] = [
    { id: "score", label: t("pdf.kind.score") },
    { id: "book", label: t("pdf.kind.book") },
    { id: "chord_chart", label: t("pdf.kind.chord_chart") },
  ];
  // Notation-program PDFs are read directly; scans and chord charts need the module.
  const vector = $derived(!!omr.inspection?.vector && omr.kind !== "chord_chart");
  const ready = $derived(
    vector || (!!omr.status?.installed && (omr.kind !== "chord_chart" || !!omr.status.ocrReady)),
  );
  const canConvert = $derived(ready && !running && (omr.kind !== "book" || page !== null));
</script>

<header class="mb-8">
  <h1 class="text-2xl text-ink">{t("nav.import")}</h1>
  <p class="mt-1 text-sm text-ink-2">{t("screens.import")}</p>
</header>

<Notice />

{#if !omr.path}
  <section
    class="grid place-items-center rounded-card border-2 border-dashed px-6 py-16 text-center transition-colors duration-fast ease-out
      {dragging ? 'border-brand bg-nav-active-bg' : 'border-border bg-card-bg'}"
  >
    <div class="mb-4 grid h-12 w-12 place-items-center rounded-pill bg-surface-2 text-brass">
      <IconUpload size={24} stroke={1.5} />
    </div>
    <h2 class="text-lg text-ink">{t("import.dropTitle")}</h2>
    <p class="mt-2 max-w-md text-sm text-ink-2">{t("import.dropHint")}</p>
    <Button variant="primary" class="mt-6" onclick={choose}>{t("import.choose")}</Button>
  </section>
{:else}
  <section class="mb-6 rounded-card border border-border bg-card-bg p-5 shadow-card">
    <div class="flex items-start gap-4">
      <div class="grid h-10 w-10 shrink-0 place-items-center rounded-pill bg-surface-2 text-brass">
        <IconFileTypePdf size={20} stroke={1.75} />
      </div>
      <div class="min-w-0 flex-1">
        <h2 class="truncate text-lg text-ink">{fileName}</h2>
        {#if omr.inspecting}
          <p class="mt-1 text-sm text-ink-muted">{t("pdf.analysing")}</p>
        {:else if omr.inspection}
          <p class="mt-1 text-sm text-ink-2">
            {t("pdf.guess", {
              n: omr.inspection.pageCount,
              kind: t(`pdf.kind.${omr.inspection.kind}`),
              pct: Math.round(omr.inspection.confidence * 100),
            })}
          </p>
          <ul class="mt-2 list-disc pl-5 text-xs text-ink-muted">
            {#each omr.inspection.reasons as r (r)}<li>{r}</li>{/each}
          </ul>
          <div
            class="mt-4 flex flex-wrap items-center gap-2"
            role="radiogroup"
            aria-label={t("pdf.kindLabel")}
          >
            <span class="mr-1 text-xs text-ink-muted">{t("pdf.kindLabel")}</span>
            {#each kinds as k (k.id)}
              <button
                type="button"
                role="radio"
                aria-checked={omr.kind === k.id}
                class="h-8 rounded-pill border px-3 text-sm transition-colors duration-fast ease-out
                  {omr.kind === k.id
                  ? 'border-transparent bg-nav-active-bg font-medium text-nav-active-fg'
                  : 'border-border text-ink-2 hover:bg-surface-2'}"
                onclick={() => (omr.kind = k.id)}
              >
                {k.label}
              </button>
            {/each}
          </div>
        {/if}
      </div>
      <Button variant="ghost" onclick={() => omr.reset()} disabled={running}
        >{t("pdf.other")}</Button
      >
    </div>
  </section>

  {#if omr.inspection}
    {#if omr.kind === "chord_chart" && ready && !running}
      <p class="mb-4 text-sm text-ink-2">{t("pdf.chordChartHint")}</p>
    {/if}
    {#if vector && !running}
      <p class="mb-4 text-sm text-ink-2">{t("pdf.vectorHint")}</p>
    {/if}
    {#if omr.status}
      {#if !ready}
        <div class="mb-6"><OmrModuleCard primary /></div>
      {/if}

      {#if omr.kind === "book"}
        <section class="mb-6 rounded-card border border-border bg-card-bg p-5 shadow-card">
          <h3 class="mb-1 text-base font-semibold text-ink">{t("pdf.choosePage")}</h3>
          <p class="mb-4 text-sm text-ink-2">{t("pdf.choosePageHint")}</p>
          {#if page === null}
            <div class="max-h-[60vh] overflow-y-auto pr-1">
              <PagePicker
                path={omr.path}
                pageCount={omr.inspection.pageCount}
                suggested={omr.inspection.pagesWithStaves}
                selected={page}
                onselect={selectPage}
              />
            </div>
          {:else}
            <div class="mb-3 flex items-center gap-3">
              <Button variant="secondary" onclick={() => ((page = null), (region = null))}>
                {t("pdf.backToPages")}
              </Button>
              <span class="text-sm text-ink-2">{t("pdf.pageN", { n: page + 1 })}</span>
            </div>
            {#if pageImage}
              <RegionCropper image={pageImage} {region} onchange={(r) => (region = r)} />
            {:else}
              <div class="aspect-[1/1.41] w-full animate-pulse rounded-card bg-surface-1"></div>
            {/if}
          {/if}
        </section>
      {/if}

      {#if running && omr.progress}
        <section
          class="rounded-card border border-border bg-card-bg p-5 shadow-card"
          aria-live="polite"
        >
          <div class="mb-2 flex items-center justify-between gap-4 text-sm">
            <span class="text-ink">
              {STAGE_LABEL[omr.progress.stage] ?? omr.progress.stage}
              {#if omr.progress.detail}
                <span class="text-ink-muted"
                  >· {OMR_STEP_LABEL[omr.progress.detail] ?? omr.progress.detail}</span
                >
              {/if}
            </span>
            <span class="tabular text-ink-2">{Math.round(omr.progress.progress * 100)}%</span>
          </div>
          <div class="h-1.5 overflow-hidden rounded-pill bg-surface-2">
            <div
              class="h-full rounded-pill bg-brand transition-[width] duration-slow ease-out"
              style="width: {omr.progress.progress * 100}%"
            ></div>
          </div>
          <div class="mt-3 flex items-center justify-between">
            <p class="text-xs text-ink-muted">{t("pdf.omrTime")}</p>
            <Button variant="ghost" onclick={() => omr.cancel()}>{t("pdf.cancel")}</Button>
          </div>
        </section>
      {:else if ready}
        <div class="flex items-center gap-3">
          <Button variant="primary" disabled={!canConvert} onclick={convert}>
            {omr.kind === "chord_chart"
              ? t("pdf.convertChart")
              : omr.kind === "book"
                ? region
                  ? t("pdf.convertRegion")
                  : t("pdf.convertPage")
                : t("pdf.convert")}
          </Button>
          {#if omr.kind === "book" && page === null}
            <span class="text-sm text-ink-muted">{t("pdf.pickFirst")}</span>
          {/if}
        </div>
      {/if}
    {/if}
  {/if}

  {#if omr.error}
    <p
      class="mt-4 rounded-card bg-btn-danger-bg px-4 py-3 text-sm whitespace-pre-line text-btn-danger-fg"
    >
      ✕ {omr.error}
    </p>
  {/if}
{/if}
