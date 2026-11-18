<script lang="ts">
  import IconMicrophone from "@tabler/icons-svelte/icons/microphone";
  import IconPlayerStopFilled from "@tabler/icons-svelte/icons/player-stop-filled";
  import Button from "./Button.svelte";
  import Toggle from "./Toggle.svelte";
  import { noteName, practice } from "../practice.svelte";
  import { t } from "../i18n";

  // Level meter: −60 dBFS → 0, −6 dBFS → 100%.
  const level = $derived(
    practice.live ? Math.min(100, Math.max(0, ((practice.live.levelDb + 60) / 54) * 100)) : 0,
  );
  const done = $derived(
    practice.counts.hit + practice.counts.timing + practice.counts.wrong + practice.counts.missed,
  );
  const fmtPct = (x: number) => `${Math.round(x * 100)}%`;
  const fmtDur = (s: number) =>
    `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, "0")}`;
</script>

<section
  class="mb-5 rounded-card border border-border bg-card-bg px-4 py-3 shadow-card"
  aria-label={t("practice.title")}
>
  <div class="flex flex-wrap items-end gap-x-5 gap-y-3">
    <label class="flex flex-col gap-1 text-xs text-ink-muted">
      {t("practice.part")}
      <select
        class="h-9 min-w-40 rounded-input border border-input-border bg-input-bg px-2 text-sm text-ink"
        value={practice.part ?? practice.parts[0] ?? ""}
        disabled={practice.running}
        onchange={(e) => (practice.part = e.currentTarget.value)}
      >
        {#each practice.parts as p (p)}<option value={p}>{p}</option>{/each}
      </select>
    </label>
    <Toggle
      pressed={practice.followTempo}
      disabled={practice.running}
      onclick={() => (practice.followTempo = !practice.followTempo)}
      title={t("practice.followHint")}
    >
      {t("practice.follow")}
    </Toggle>
    <Toggle
      pressed={practice.waitForMe}
      disabled={practice.running}
      onclick={() => (practice.waitForMe = !practice.waitForMe)}
      title={t("practice.waitHint")}
    >
      {t("practice.wait")}
    </Toggle>
    <Toggle
      pressed={practice.countIn}
      disabled={practice.running}
      onclick={() => (practice.countIn = !practice.countIn)}
    >
      {t("player.countIn")}
    </Toggle>
    <div class="ml-auto">
      {#if practice.running}
        <Button variant="primary" onclick={() => practice.stop()}>
          <IconPlayerStopFilled size={16} />
          {t("practice.stop")}
        </Button>
      {:else}
        <Button variant="primary" disabled={practice.starting} onclick={() => practice.start()}>
          <IconMicrophone size={16} stroke={1.75} />
          {t("practice.start")}
        </Button>
      {/if}
    </div>
  </div>

  {#if !practice.running && !practice.result}
    <p class="mt-3 text-xs text-ink-muted">{t("practice.headphones")}</p>
  {/if}

  {#if practice.running}
    <div class="mt-4 flex flex-wrap items-center gap-x-6 gap-y-2 text-sm">
      <div class="flex items-center gap-2" title={practice.device ?? ""}>
        <IconMicrophone size={16} stroke={1.75} class="text-ink-muted" />
        <div
          class="h-2 w-32 overflow-hidden rounded-pill bg-surface-2"
          aria-label={t("practice.level")}
        >
          <div
            class="h-full rounded-pill bg-brand transition-[width] duration-fast"
            style="width: {level}%"
          ></div>
        </div>
      </div>
      <span class="tabular text-ink-2">
        {t("practice.heard")}
        <strong class="text-ink"
          >{practice.live?.pitch ? noteName(practice.live.pitch) : "–"}</strong
        >
      </span>
      <span class="tabular text-ink-2">
        {t("practice.speed")}
        <strong class="text-ink">{Math.round((practice.live?.speed ?? 1) * 100)}%</strong>
      </span>
      {#if practice.live?.waiting}
        <span class="text-brass-text" aria-live="polite">{t("practice.waiting")}</span>
      {/if}
      <span class="tabular ml-auto text-xs text-ink-muted">{done}/{practice.expectedCount}</span>
    </div>
  {/if}

  {#if practice.running || practice.result}
    <ul class="mt-3 flex flex-wrap gap-2 text-xs font-medium" aria-label={t("practice.legend")}>
      <li class="rounded-pill bg-chip-good-bg px-2.5 py-1 text-chip-good-fg">
        ✓ {t("practice.hits")}
        {practice.counts.hit}
      </li>
      <li class="rounded-pill bg-chip-warning-bg px-2.5 py-1 text-chip-warning-fg">
        ~ {t("practice.offTime")}
        {practice.counts.timing}
      </li>
      <li class="rounded-pill bg-btn-danger-bg px-2.5 py-1 text-btn-danger-fg">
        ✕ {t("practice.wrong")}
        {practice.counts.wrong}
      </li>
      <li class="rounded-pill bg-surface-2 px-2.5 py-1 text-ink-2">
        – {t("practice.missed")}
        {practice.counts.missed}
      </li>
    </ul>
  {/if}

  {#if practice.result && !practice.running}
    {@const r = practice.result}
    <p class="mt-3 text-sm text-ink" aria-live="polite">
      {t("practice.summary", {
        acc: fmtPct(r.stats.accuracy),
        timing: fmtPct(r.stats.timing),
        dur: fmtDur(r.durationS),
        bpm: Math.round(r.bpm),
      })}
      {#if r.sessionId}<span class="text-good">✓ {t("practice.saved")}</span>{:else}<span
          class="text-ink-muted">{t("practice.tooShort")}</span
        >{/if}
    </p>
  {/if}

  {#if practice.error}
    <p class="mt-3 text-sm text-critical">✕ {practice.error}</p>
  {/if}
</section>
