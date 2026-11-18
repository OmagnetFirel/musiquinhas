<script lang="ts">
  import IconFileMusic from "@tabler/icons-svelte/icons/file-music";
  import IconTrash from "@tabler/icons-svelte/icons/trash";
  import Button from "../components/Button.svelte";
  import Notice from "../components/Notice.svelte";
  import { t } from "../i18n";
  import { library } from "../library.svelte";
  import { player } from "../player.svelte";
  import { review } from "../review.svelte";
  import { router } from "../router.svelte";
  import type { ScoreSummary } from "../ipc";
  import { chartStore } from "../chart.svelte";

  $effect(() => {
    void library.refresh();
  });

  async function openScore(id: string): Promise<void> {
    router.go("player");
    await player.open(id);
  }

  // OMR results open in the review screen until someone marks them as reviewed.
  async function openCard(s: ScoreSummary): Promise<void> {
    if (s.reviewStatus === "needs_review") {
      router.go("review");
      await review.open(s.id);
    } else await openScore(s.id);
  }

  interface Item {
    kind: "score" | "chart";
    id: string;
    title: string;
    composer: string | null;
    reviewed: boolean;
    label: string;
    updatedAt: string;
    score?: ScoreSummary;
  }

  const items = $derived<Item[]>(
    [
      ...library.scores.map((s) => ({
        kind: "score" as const,
        id: s.id,
        title: s.title,
        composer: s.composer,
        reviewed: s.reviewStatus === "reviewed",
        label: s.source === "music_xml" ? "MusicXML" : "PDF",
        updatedAt: s.updatedAt,
        score: s,
      })),
      ...library.charts.map((c) => ({
        kind: "chart" as const,
        id: c.id,
        title: c.title,
        composer: c.composer,
        reviewed: c.reviewStatus === "reviewed",
        label: t("library.chart"),
        updatedAt: c.updatedAt,
      })),
    ].sort((a, b) => b.updatedAt.localeCompare(a.updatedAt)),
  );

  async function openItem(i: Item): Promise<void> {
    if (i.kind === "chart") {
      router.go("chart");
      await chartStore.open(i.id);
    } else if (i.score) await openCard(i.score);
  }

  function importAndOpen(): void {
    router.go("import");
  }
</script>

<header class="mb-8 flex items-end justify-between gap-4">
  <div>
    <h1 class="text-2xl text-ink">{t("library.title")}</h1>
    <p class="mt-1 text-sm text-ink-2">{t("app.tagline")}</p>
  </div>
  <Button variant="primary" onclick={importAndOpen}>{t("library.importAction")}</Button>
</header>

<Notice />

{#if items.length === 0}
  <section
    class="grid place-items-center rounded-card border border-dashed border-border bg-card-bg px-6 py-16 text-center shadow-card"
  >
    <div class="mb-4 grid h-12 w-12 place-items-center rounded-pill bg-surface-2 text-brass">
      <IconFileMusic size={24} stroke={1.5} />
    </div>
    <h2 class="text-lg text-ink">{t("library.empty")}</h2>
    <p class="mt-2 max-w-sm text-sm text-ink-2">{t("library.emptyHint")}</p>
  </section>
{:else}
  <p class="tabular mb-3 text-xs text-ink-muted">
    {t("library.count", { n: items.length })}
  </p>
  <ul class="grid grid-cols-[repeat(auto-fill,minmax(240px,1fr))] gap-4">
    {#each items as s (s.kind + s.id)}
      <li
        class="group relative rounded-card border border-card-border bg-card-bg shadow-card transition-colors duration-fast ease-out hover:bg-surface-2"
      >
        <button
          type="button"
          class="flex w-full flex-col items-start gap-1 p-4 text-left"
          onclick={() => openItem(s)}
        >
          <span class="flex w-full items-start justify-between gap-2">
            <span class="font-display text-lg leading-tight font-semibold text-ink">{s.title}</span>
          </span>
          <span class="text-sm text-ink-2">{s.composer ?? t("library.unknownComposer")}</span>
          <span class="mt-3 flex gap-2">
            {#if s.reviewed}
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
            <span class="rounded-pill bg-surface-2 px-2.5 py-0.5 text-xs text-ink-2">
              {s.label}
            </span>
          </span>
        </button>
        <button
          type="button"
          class="absolute top-3 right-3 grid h-8 w-8 place-items-center rounded-input text-ink-muted opacity-0 transition-opacity duration-fast group-hover:opacity-100 hover:bg-btn-danger-bg hover:text-btn-danger-fg focus-visible:opacity-100"
          title={t("library.remove")}
          aria-label={t("library.removeNamed", { title: s.title })}
          onclick={() => (s.kind === "chart" ? library.removeChart(s.id) : library.remove(s.id))}
        >
          <IconTrash size={16} stroke={1.75} />
        </button>
      </li>
    {/each}
  </ul>
{/if}
