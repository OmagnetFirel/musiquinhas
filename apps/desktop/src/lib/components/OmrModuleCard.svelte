<script lang="ts">
  import IconPuzzle from "@tabler/icons-svelte/icons/puzzle";
  import Button from "./Button.svelte";
  import { formatMB, omr } from "../omr.svelte";
  import { t } from "../i18n";

  interface Props {
    /** Show as the screen's main call to action (primary button). */
    primary?: boolean;
    compact?: boolean;
  }
  let { primary = false, compact = false }: Props = $props();

  const stageLabel: Record<string, string> = {
    download: t("omr.downloading"),
    extract: t("omr.extracting"),
    ocr: t("omr.downloadingOcr"),
    done: t("omr.finishing"),
  };
  const pct = $derived(
    omr.module ? Math.round((omr.module.received / Math.max(1, omr.module.total)) * 100) : 0,
  );
</script>

<div class="rounded-card border border-border bg-card-bg p-5 shadow-card">
  <div class="flex items-start gap-4">
    <div class="grid h-10 w-10 shrink-0 place-items-center rounded-pill bg-surface-2 text-brass">
      <IconPuzzle size={20} stroke={1.75} />
    </div>
    <div class="min-w-0 flex-1">
      <h3 class="text-base font-semibold text-ink">{t("omr.title")}</h3>
      {#if !compact}
        <p class="mt-1 text-sm text-ink-2">{t("omr.description")}</p>
      {/if}

      {#if omr.module}
        <div class="mt-4">
          <div class="mb-1 flex justify-between text-xs text-ink-2">
            <span>{stageLabel[omr.module.stage] ?? omr.module.stage}</span>
            {#if omr.module.stage === "download" || omr.module.stage === "ocr"}
              <span class="tabular"
                >{formatMB(omr.module.received)} / {formatMB(omr.module.total)} · {pct}%</span
              >
            {/if}
          </div>
          <div class="h-1.5 overflow-hidden rounded-pill bg-surface-2">
            <div
              class="h-full rounded-pill bg-brand transition-[width] duration-base ease-out
                {omr.module.stage === 'extract' ? 'animate-pulse' : ''}"
              style="width: {omr.module.stage === 'extract' ? 100 : pct}%"
            ></div>
          </div>
        </div>
      {:else if omr.status?.installed && omr.status.ocrReady}
        <p class="mt-3 text-sm text-good">✓ {t("omr.installed", { v: omr.status.version })}</p>
      {:else if omr.status?.installed}
        <p class="mt-2 text-sm text-ink-2">
          {t("omr.needsUpdate", { mb: formatMB(omr.status.downloadBytes) })}
        </p>
        <Button
          variant={primary ? "primary" : "secondary"}
          class="mt-3"
          onclick={() => omr.install()}
        >
          {t("omr.update")}
        </Button>
      {:else if omr.status}
        <p class="mt-2 text-xs text-ink-muted">
          {t("omr.size", { mb: formatMB(omr.status.downloadBytes) })}
        </p>
        <Button
          variant={primary ? "primary" : "secondary"}
          class="mt-3"
          onclick={() => omr.install()}
        >
          {t("omr.install")}
        </Button>
      {/if}
      {#if omr.moduleError}
        <p class="mt-3 text-sm text-critical">✕ {omr.moduleError}</p>
      {/if}
    </div>
  </div>
</div>
