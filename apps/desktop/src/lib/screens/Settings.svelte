<script lang="ts">
  import Button from "../components/Button.svelte";
  import OmrModuleCard from "../components/OmrModuleCard.svelte";
  import Toggle from "../components/Toggle.svelte";
  import { settings } from "../settings.svelte";
  import { omr } from "../omr.svelte";
  import { t } from "../i18n";
  import { api, getAppInfo, hasBackend, type AppInfo, type AudioStatus } from "../ipc";
  import { player } from "../player.svelte";
  import { verovioVersion } from "../verovio/client";

  let status = $state<AudioStatus | null>(null);
  let info = $state<AppInfo | null>(null);

  async function refresh(): Promise<void> {
    if (!hasBackend()) return;
    [status, info] = await Promise.all([api.audioStatus(), getAppInfo()]);
  }

  $effect(() => {
    void refresh();
    void omr.init();
    // Latency is measured from live callbacks; refresh a few times while open.
    const timer = setInterval(() => void refresh(), 2000);
    return () => clearInterval(timer);
  });

  const latencyOk = $derived((status?.latencyMs ?? Infinity) < 30);
</script>

<header class="mb-8">
  <h1 class="text-2xl text-ink">{t("nav.settings")}</h1>
  <p class="mt-1 text-sm text-ink-2">{t("screens.settings")}</p>
</header>

<section class="mb-6 rounded-card border border-border bg-card-bg p-5 shadow-card">
  <h2 class="mb-4 text-lg text-ink">{t("settings.audio")}</h2>
  {#if !status}
    <p class="text-sm text-ink-muted">…</p>
  {:else if !status.available}
    <p class="text-sm text-critical">✕ {status.error}</p>
  {:else}
    <dl class="grid grid-cols-[max-content_1fr] gap-x-6 gap-y-2 text-sm">
      <dt class="text-ink-muted">{t("settings.device")}</dt>
      <dd class="text-ink">{status.device}</dd>
      <dt class="text-ink-muted">{t("settings.sampleRate")}</dt>
      <dd class="tabular text-ink">{status.sampleRate} Hz</dd>
      <dt class="text-ink-muted">{t("settings.buffer")}</dt>
      <dd class="tabular text-ink">
        {status.bufferFrames ? `${status.bufferFrames} amostras` : t("settings.bufferDefault")}
      </dd>
      <dt class="text-ink-muted">{t("settings.latency")}</dt>
      <dd class="tabular {latencyOk ? 'text-good' : 'text-warning'}">
        {#if status.latencyMs !== null}
          {latencyOk ? "✓" : "~"}
          {status.latencyMs.toFixed(1)} ms
        {:else}
          {t("settings.measuring")}
        {/if}
      </dd>
      <dt class="text-ink-muted">SoundFont</dt>
      <dd class="text-ink">
        {status.soundfont ?? "–"}
        {#if status.synthReady}
          <span class="text-good">✓ {t("settings.loaded")}</span>
        {:else if status.error}
          <span class="text-critical">✕ {status.error}</span>
        {:else}
          <span class="text-ink-muted">{t("settings.loading")}</span>
        {/if}
      </dd>
    </dl>
  {/if}
</section>

<section class="mb-6 rounded-card border border-border bg-card-bg p-5 shadow-card">
  <h2 class="mb-3 text-lg text-ink">{t("settings.appearance")}</h2>
  <Toggle
    pressed={settings.functionColors}
    onclick={() => settings.setFunctionColors(!settings.functionColors)}
  >
    {t("settings.functionColors")}
  </Toggle>
  <p class="mt-2 text-xs text-ink-muted">{t("settings.functionColorsHint")}</p>
</section>

<section class="mb-6">
  <h2 class="mb-3 text-lg text-ink">{t("settings.modules")}</h2>
  <OmrModuleCard />
  {#if omr.status?.installed}
    <Button variant="danger" class="mt-3" onclick={() => omr.uninstall()}
      >{t("omr.uninstall")}</Button
    >
  {/if}
</section>

<section class="mb-6 rounded-card border border-border bg-card-bg p-5 shadow-card">
  <h2 class="mb-4 text-lg text-ink">{t("settings.about")}</h2>
  <dl class="grid grid-cols-[max-content_1fr] gap-x-6 gap-y-2 text-sm">
    <dt class="text-ink-muted">Musiquinhas</dt>
    <dd class="tabular text-ink">{info?.version ?? "–"}</dd>
    <dt class="text-ink-muted">Verovio</dt>
    <dd class="tabular text-ink">{verovioVersion() || "–"}</dd>
    {#if player.timings}
      <dt class="text-ink-muted">{t("settings.lastRender")}</dt>
      <dd class="tabular text-ink">
        {t("player.renderTime", {
          first: Math.round(player.timings.firstPageMs),
          all: Math.round(player.timings.allPagesMs),
        })}
      </dd>
    {/if}
    <dt class="text-ink-muted">{t("settings.data")}</dt>
    <dd class="truncate text-ink-2">{info?.dataDir ?? "–"}</dd>
  </dl>
  <Button variant="ghost" class="mt-4" onclick={refresh}>{t("settings.refresh")}</Button>
</section>
