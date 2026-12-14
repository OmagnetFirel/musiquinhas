<script lang="ts">
  import IconMicrophone from "@tabler/icons-svelte/icons/microphone";
  import IconPlayerStopFilled from "@tabler/icons-svelte/icons/player-stop-filled";
  import IconPiano from "@tabler/icons-svelte/icons/piano";
  import IconRefresh from "@tabler/icons-svelte/icons/refresh";
  import IconRestart from "@tabler/icons-svelte/icons/player-skip-back";
  import Button from "./Button.svelte";
  import Toggle from "./Toggle.svelte";
  import { noteName, practice } from "../practice.svelte";
  import { player } from "../player.svelte";
  import { INSTRUMENTS, INSTRUMENT_GROUPS } from "../instruments";
  import { hasHands, type Hand } from "../practice/hands";
  import { t } from "../i18n";

  $effect(() => {
    void practice.refreshInputs();
  });

  const partIndex = $derived(
    Math.max(
      0,
      player.parts.findIndex((p) => p.name === (practice.part ?? practice.parts[0])),
    ),
  );
  const currentPart = $derived(player.parts[partIndex]);
  const usingMidi = $derived(practice.midiInput !== null);
  const handOptions: { id: Hand; label: string }[] = [
    { id: "both", label: t("practice.handBoth") },
    { id: "upper", label: t("practice.handUpper") },
    { id: "lower", label: t("practice.handLower") },
  ];

  // Level meter: −60 dBFS → 0, −6 dBFS → 100%.
  const level = $derived(
    practice.live?.levelDb != null
      ? Math.min(100, Math.max(0, ((practice.live.levelDb + 60) / 54) * 100))
      : 0,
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
    {#if currentPart && hasHands(currentPart.tracks)}
      <label class="flex flex-col gap-1 text-xs text-ink-muted" title={t("practice.handsHint")}>
        {t("practice.hands")}
        <select
          class="h-9 min-w-40 rounded-input border border-input-border bg-input-bg px-2 text-sm text-ink"
          value={practice.hand}
          disabled={practice.running}
          onchange={(e) => (practice.hand = e.currentTarget.value as Hand)}
        >
          {#each handOptions as h (h.id)}<option value={h.id}>{h.label}</option>{/each}
        </select>
      </label>
    {/if}
    {#if currentPart}
      <label
        class="flex flex-col gap-1 text-xs text-ink-muted"
        title={t("practice.instrumentHint")}
      >
        {t("practice.instrument")}
        <select
          class="h-9 min-w-40 rounded-input border border-input-border bg-input-bg px-2 text-sm text-ink"
          value={currentPart.program}
          disabled={practice.running}
          onchange={(e) => player.setProgram(partIndex, Number(e.currentTarget.value))}
        >
          {#each INSTRUMENT_GROUPS as group (group)}
            <optgroup label={group}>
              {#each INSTRUMENTS.filter((x) => x.group === group) as inst (inst.program)}
                <option value={inst.program}>{inst.name}</option>
              {/each}
            </optgroup>
          {/each}
        </select>
      </label>
    {/if}
    <div class="flex flex-col gap-1 text-xs text-ink-muted">
      <label for="practice-input">{t("practice.input")}</label>
      <div class="flex gap-1">
        <select
          id="practice-input"
          class="h-9 min-w-40 rounded-input border border-input-border bg-input-bg px-2 text-sm text-ink"
          value={practice.midiInput ?? ""}
          disabled={practice.running}
          onchange={(e) => practice.setInput(e.currentTarget.value || null)}
        >
          <option value="">{t("practice.microphone")}</option>
          {#each practice.midiInputs as name (name)}<option value={name}>{name}</option>{/each}
        </select>
        <button
          type="button"
          class="grid h-9 w-9 place-items-center rounded-input border border-input-border bg-input-bg text-ink-2 hover:text-ink disabled:opacity-50"
          disabled={practice.running || practice.loadingInputs}
          onclick={() => practice.refreshInputs()}
          title={t("practice.refreshInputs")}
          aria-label={t("practice.refreshInputs")}
        >
          <IconRefresh
            size={16}
            stroke={1.75}
            class={practice.loadingInputs ? "animate-spin" : ""}
          />
        </button>
      </div>
    </div>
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
      pressed={practice.playAlong}
      disabled={practice.running}
      onclick={() => practice.setPlayAlong(!practice.playAlong)}
      title={t("practice.playAlongHint")}
    >
      {t("practice.playAlong")}
    </Toggle>
    <Toggle
      pressed={practice.countIn}
      disabled={practice.running}
      onclick={() => (practice.countIn = !practice.countIn)}
    >
      {t("player.countIn")}
    </Toggle>
    <div class="ml-auto flex items-center gap-2">
      <Button
        onclick={() => practice.restart()}
        disabled={practice.starting}
        title={t("practice.restartHint")}
      >
        <IconRestart size={16} stroke={1.75} />
        {t("practice.restart")}
      </Button>
      {#if practice.running}
        <Button variant="primary" onclick={() => practice.stop()}>
          <IconPlayerStopFilled size={16} />
          {t("practice.stop")}
        </Button>
      {:else}
        <Button variant="primary" disabled={practice.starting} onclick={() => practice.start()}>
          {#if usingMidi}<IconPiano size={16} stroke={1.75} />{:else}<IconMicrophone
              size={16}
              stroke={1.75}
            />{/if}
          {t("practice.start")}
        </Button>
      {/if}
    </div>
  </div>

  {#if !practice.running && !practice.result}
    <p class="mt-3 text-xs text-ink-muted">
      {usingMidi ? t("practice.midiHint") : t("practice.headphones")}
      {#if !usingMidi && !practice.loadingInputs && !practice.midiInputs.length}
        <span class="block">{t("practice.noMidi")}.</span>
      {/if}
    </p>
  {/if}

  {#if practice.running}
    <div class="mt-4 flex flex-wrap items-center gap-x-6 gap-y-2 text-sm">
      {#if practice.live?.levelDb == null && usingMidi}
        <span class="flex items-center gap-2 text-ink-2">
          <IconPiano size={16} stroke={1.75} class="text-ink-muted" />
          {t("practice.midiDevice", { name: practice.device ?? "" })}
        </span>
      {:else}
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
      {/if}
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
