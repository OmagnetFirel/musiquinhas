<script lang="ts">
  import IconMetronome from "@tabler/icons-svelte/icons/metronome";
  import IconMinus from "@tabler/icons-svelte/icons/minus";
  import IconPlus from "@tabler/icons-svelte/icons/plus";
  import IconVolumeOff from "@tabler/icons-svelte/icons/volume-off";
  import IconHeadphones from "@tabler/icons-svelte/icons/headphones";
  import IconRepeat from "@tabler/icons-svelte/icons/repeat";
  import IconX from "@tabler/icons-svelte/icons/x";
  import IconHourglass from "@tabler/icons-svelte/icons/hourglass";
  import Button from "../components/Button.svelte";
  import Toggle from "../components/Toggle.svelte";
  import ScoreView from "../components/ScoreView.svelte";
  import PracticePanel from "../components/PracticePanel.svelte";
  import Mascot from "../components/Mascot.svelte";
  import HarmonyPanel from "../components/harmony/HarmonyPanel.svelte";
  import { settings } from "../settings.svelte";
  import { INSTRUMENTS, INSTRUMENT_GROUPS } from "../instruments";
  import { player, SPEED_MAX, SPEED_MIN, TRANSPOSE_RANGE } from "../player.svelte";
  import { router } from "../router.svelte";
  import { t } from "../i18n";
  import { PATTERNS } from "../chart.svelte";

  const speedPct = $derived(Math.round(player.speed * 100));
  const bpm = $derived(Math.round(player.bpm));
  const loopOn = $derived(player.loopA !== null && player.loopB !== null);

  function measureLabel(tick: number | null): string {
    if (tick === null || !player.timeline) return "–";
    const q = tick / player.ppq;
    const i = player.timeline.measures.findLastIndex((m) => m.q <= q + 1e-9);
    return String(i + 1);
  }
</script>

{#if !player.score}
  <header class="mb-8">
    <h1 class="text-2xl text-ink">{t("nav.player")}</h1>
    <p class="mt-1 text-sm text-ink-2">{t("screens.player")}</p>
  </header>
  <div class="rounded-card border border-border bg-card-bg px-6 py-12 text-center shadow-card">
    <p class="text-sm text-ink-2">{t("player.noScore")}</p>
    <Button variant="primary" class="mt-4" onclick={() => router.go("library")}>
      {t("player.openLibrary")}
    </Button>
  </div>
{:else}
  <header class="mb-5 flex items-end justify-between gap-4">
    <div class="min-w-0">
      <h1 class="truncate text-2xl text-ink">{player.score.title}</h1>
      {#if player.score.composer}
        <p class="mt-1 truncate text-sm text-ink-2">{player.score.composer}</p>
      {/if}
    </div>
    {#if player.timings}
      <p class="tabular shrink-0 text-xs text-ink-muted" title={t("player.renderTimeHint")}>
        {t("player.renderTime", {
          first: Math.round(player.timings.firstPageMs),
          all: Math.round(player.timings.allPagesMs),
        })}
      </p>
    {/if}
  </header>

  {#if router.current === "practice"}
    <PracticePanel />
  {/if}

  <!-- Controls -->
  <section
    class="mb-5 flex flex-wrap items-center gap-x-6 gap-y-3 rounded-card border border-border bg-card-bg px-4 py-3 shadow-card"
    aria-label={t("player.controls")}
  >
    <div class="flex items-center gap-2">
      <span class="text-xs text-ink-muted">{t("player.tempo")}</span>
      <button
        type="button"
        class="grid h-8 w-8 place-items-center rounded-input text-ink-2 hover:bg-surface-2"
        title={t("player.slower")}
        onclick={() => player.setSpeed(player.speed - 0.05)}
      >
        <IconMinus size={16} />
      </button>
      <input
        type="range"
        min={SPEED_MIN * 100}
        max={SPEED_MAX * 100}
        step="5"
        value={speedPct}
        oninput={(e) => player.setSpeed(Number(e.currentTarget.value) / 100)}
        class="w-32 accent-brand"
        aria-label={t("player.tempo")}
      />
      <button
        type="button"
        class="grid h-8 w-8 place-items-center rounded-input text-ink-2 hover:bg-surface-2"
        title={t("player.faster")}
        onclick={() => player.setSpeed(player.speed + 0.05)}
      >
        <IconPlus size={16} />
      </button>
      <span class="tabular w-28 text-sm text-ink">
        {speedPct}% · ♩ = {bpm}
      </span>
    </div>

    <div class="flex items-center gap-2">
      <span class="text-xs text-ink-muted">{t("player.transpose")}</span>
      <button
        type="button"
        class="grid h-8 w-8 place-items-center rounded-input text-ink-2 hover:bg-surface-2 disabled:opacity-40"
        disabled={player.transpose <= -TRANSPOSE_RANGE}
        title={t("player.down")}
        onclick={() => player.setTranspose(player.transpose - 1)}
      >
        <IconMinus size={16} />
      </button>
      <span class="tabular w-10 text-center text-sm text-ink">
        {player.transpose > 0 ? `+${player.transpose}` : player.transpose}
      </span>
      <button
        type="button"
        class="grid h-8 w-8 place-items-center rounded-input text-ink-2 hover:bg-surface-2 disabled:opacity-40"
        disabled={player.transpose >= TRANSPOSE_RANGE}
        title={t("player.up")}
        onclick={() => player.setTranspose(player.transpose + 1)}
      >
        <IconPlus size={16} />
      </button>
    </div>

    <div class="flex items-center gap-2">
      <Toggle pressed={player.metronome} onclick={() => player.toggleMetronome()}>
        <IconMetronome size={18} stroke={1.75} />
        {t("player.metronome")}
      </Toggle>
      <Toggle pressed={player.countIn} onclick={() => player.toggleCountIn()}>
        <IconHourglass size={18} stroke={1.75} />
        {t("player.countIn")}
      </Toggle>
    </div>

    <div class="flex items-center gap-2">
      <IconRepeat size={18} stroke={1.75} class="text-ink-muted" />
      <Button variant="secondary" onclick={() => player.markLoop("a")}>
        A <span class="tabular text-ink-muted">{measureLabel(player.loopA)}</span>
      </Button>
      <Button variant="secondary" onclick={() => player.markLoop("b")}>
        B <span class="tabular text-ink-muted"
          >{measureLabel(player.loopB === null ? null : player.loopB - 1)}</span
        >
      </Button>
      {#if loopOn || player.loopA !== null}
        <Button variant="ghost" onclick={() => player.clearLoop()} title={t("player.clearLoop")}>
          <IconX size={16} />
        </Button>
      {/if}
    </div>
  </section>

  <HarmonyPanel />

  {#if player.audioError}
    <p class="mb-4 rounded-card bg-btn-danger-bg px-4 py-2 text-sm text-btn-danger-fg">
      ✕ {player.audioError}
    </p>
  {/if}
  {#if player.error}
    <p class="mb-4 rounded-card bg-btn-danger-bg px-4 py-2 text-sm text-btn-danger-fg">
      ✕ {player.error}
    </p>
  {/if}

  <div class="flex items-start gap-5">
    <div class="min-w-0 flex-1">
      <ScoreView />
    </div>

    <div class="sticky top-0 flex w-64 shrink-0 flex-col gap-4">
      {#if settings.mascot}
        <Mascot active={router.current === "player" || router.current === "practice"} />
      {/if}
      <aside
        class="rounded-card border border-border bg-card-bg p-4 shadow-card"
        aria-label={t("player.parts")}
      >
        <h2 class="mb-3 text-lg text-ink">{t("player.parts")}</h2>
        {#if !player.parts.length}
          <p class="text-sm text-ink-muted">{t("player.loadingParts")}</p>
        {/if}
        <ul class="flex flex-col gap-4">
          {#each player.parts as part, i (part.name)}
            <li>
              <div class="mb-1.5 flex items-center justify-between gap-2">
                <span class="truncate text-sm font-medium text-ink">{part.name}</span>
                <span class="flex gap-1">
                  <button
                    type="button"
                    class="grid h-7 w-7 place-items-center rounded-input {part.muted
                      ? 'bg-nav-active-bg text-nav-active-fg'
                      : 'text-ink-muted hover:bg-surface-2'}"
                    aria-pressed={part.muted}
                    title={t("player.mute")}
                    onclick={() => player.toggleMute(i)}
                  >
                    <IconVolumeOff size={16} stroke={1.75} />
                  </button>
                  <button
                    type="button"
                    class="grid h-7 w-7 place-items-center rounded-input {part.solo
                      ? 'bg-nav-active-bg text-nav-active-fg'
                      : 'text-ink-muted hover:bg-surface-2'}"
                    aria-pressed={part.solo}
                    title={t("player.solo")}
                    onclick={() => player.toggleSolo(i)}
                  >
                    <IconHeadphones size={16} stroke={1.75} />
                  </button>
                </span>
              </div>
              <select
                class="h-9 w-full rounded-input border border-input-border bg-input-bg px-2 text-sm text-ink"
                value={part.program}
                onchange={(e) => player.setProgram(i, Number(e.currentTarget.value))}
                aria-label={t("player.instrumentFor", { part: part.name })}
              >
                {#each INSTRUMENT_GROUPS as group (group)}
                  <optgroup label={group}>
                    {#each INSTRUMENTS.filter((x) => x.group === group) as inst (inst.program)}
                      <option value={inst.program}>{inst.name}</option>
                    {/each}
                  </optgroup>
                {/each}
              </select>
            </li>
          {/each}
        </ul>

        {#if player.chords.length}
          <div class="mt-5 border-t border-border pt-4">
            <Toggle
              pressed={player.accompaniment}
              onclick={() => player.setAccompaniment(!player.accompaniment)}
            >
              {t("player.accompaniment")}
            </Toggle>
            <p class="mt-2 text-xs text-ink-muted">
              {t("player.accompanimentHint", { n: player.chords.length })}
            </p>
            {#if player.accompaniment}
              <select
                class="mt-3 h-9 w-full rounded-input border border-input-border bg-input-bg px-2 text-sm text-ink"
                value={player.accompPattern}
                onchange={(e) => player.setAccompaniment(true, e.currentTarget.value)}
                aria-label={t("chart.pattern")}
              >
                {#each PATTERNS as p (p.id)}<option value={p.id}>{p.label}</option>{/each}
              </select>
              <select
                class="mt-2 h-9 w-full rounded-input border border-input-border bg-input-bg px-2 text-sm text-ink"
                value={player.accompProgram}
                onchange={(e) =>
                  player.setAccompaniment(true, undefined, Number(e.currentTarget.value))}
                aria-label={t("chart.instrument")}
              >
                {#each INSTRUMENT_GROUPS as group (group)}
                  <optgroup label={group}>
                    {#each INSTRUMENTS.filter((x) => x.group === group) as inst (inst.program)}
                      <option value={inst.program}>{inst.name}</option>
                    {/each}
                  </optgroup>
                {/each}
              </select>
            {/if}
          </div>
        {/if}
      </aside>
    </div>
  </div>
{/if}
