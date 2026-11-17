<script lang="ts">
  import IconFileMusic from "@tabler/icons-svelte/icons/file-music";
  import Button from "../components/Button.svelte";
  import { t } from "../i18n";
  import type { AppInfo } from "../ipc";

  interface Props {
    info: AppInfo | null;
    onimport: () => void;
  }
  let { info, onimport }: Props = $props();
</script>

<header class="mb-8 flex items-end justify-between gap-4">
  <div>
    <h1 class="text-2xl text-ink">{t("library.title")}</h1>
    <p class="mt-1 text-sm text-ink-2">{t("app.tagline")}</p>
  </div>
  <Button variant="primary" onclick={onimport}>{t("library.importAction")}</Button>
</header>

{#if !info || info.scoreCount === 0}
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
  <p class="tabular text-sm text-ink-2">{t("library.count", { n: info.scoreCount })}</p>
{/if}

<!-- Palette preview: functional harmony + status chips (validates tokens in both themes). -->
<section class="mt-10" aria-label="Amostra de cores">
  <h2 class="mb-3 text-lg text-ink">Campo harmônico de Dó maior</h2>
  <div class="flex flex-wrap gap-2">
    {#each [["C", "I", "tonic"], ["Dm", "ii", "subdominant"], ["Em", "iii", "tonic"], ["F", "IV", "subdominant"], ["G7", "V", "dominant"], ["Am", "vi", "tonic"], ["B°", "vii°", "dominant"]] as [chord, degree, fn] (degree)}
      <span
        class="fn-chip relative inline-flex items-center gap-1.5 overflow-hidden rounded-pill border px-3 py-1 text-sm font-medium text-ink"
        style="--fn: var(--fn-{fn}); border-color: var(--fn-{fn})"
      >
        {chord} <span class="text-ink-2">· {degree}</span>
      </span>
    {/each}
  </div>
  <div class="mt-4 flex gap-2">
    <span class="rounded-pill bg-chip-good-bg px-3 py-1 text-xs font-medium text-chip-good-fg"
      >✓ {t("library.reviewed")}</span
    >
    <span class="rounded-pill bg-chip-warning-bg px-3 py-1 text-xs font-medium text-chip-warning-fg"
      >~ {t("library.needsReview")}</span
    >
  </div>
  {#if info}
    <p class="mt-6 text-xs text-ink-muted">
      {t("status.storageReady")} · schema v{info.schemaVersion} · {t("status.version", {
        v: info.version,
      })}
    </p>
  {/if}
</section>

<style>
  .fn-chip::before {
    content: "";
    position: absolute;
    inset: 0;
    background: var(--fn);
    opacity: var(--fn-highlight-opacity);
    z-index: -1;
  }
  .fn-chip {
    isolation: isolate;
  }
</style>
