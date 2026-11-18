<script lang="ts">
  import IconPlayerPlayFilled from "@tabler/icons-svelte/icons/player-play-filled";
  import IconPlayerPauseFilled from "@tabler/icons-svelte/icons/player-pause-filled";
  import IconPlayerSkipBack from "@tabler/icons-svelte/icons/player-skip-back";
  import IconRepeat from "@tabler/icons-svelte/icons/repeat";
  import IconMetronome from "@tabler/icons-svelte/icons/metronome";
  import { t } from "../i18n";
  import { formatTime, player } from "../player.svelte";
  import { router } from "../router.svelte";

  const ready = $derived(!!player.song);
  const loopOn = $derived(player.loopA !== null && player.loopB !== null);

  // Smooth progress/time display between 60 Hz engine updates.
  let now = $state(performance.now());
  $effect(() => {
    let raf = 0;
    const f = (ts: number) => {
      now = ts;
      raf = requestAnimationFrame(f);
    };
    raf = requestAnimationFrame(f);
    return () => cancelAnimationFrame(raf);
  });
  const tick = $derived(player.estimateTick(now));
  const fraction = $derived(player.durationTicks ? Math.min(1, tick / player.durationTicks) : 0);
  const elapsedMs = $derived(
    player.song ? (fraction * player.song.durationMs) / Math.max(player.speed, 0.01) : 0,
  );
  const totalMs = $derived(player.song ? player.song.durationMs / Math.max(player.speed, 0.01) : 0);

  function seekFromPointer(e: PointerEvent): void {
    const el = e.currentTarget as HTMLElement;
    const r = el.getBoundingClientRect();
    const f = Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
    void player.seek(f * player.durationTicks);
  }

  function onKey(e: KeyboardEvent): void {
    const target = e.target as HTMLElement | null;
    if (target?.closest("input, select, textarea, [contenteditable]")) return;
    if (e.code === "Space" && ready) {
      e.preventDefault();
      void player.togglePlay();
    }
  }

  const ctrl =
    "grid h-9 w-9 place-items-center rounded-input text-player-fg/80 transition-colors duration-fast ease-out hover:bg-player-fg/10 hover:text-player-fg disabled:opacity-40";
</script>

<svelte:window onkeydown={onKey} />

<footer
  class="flex h-16 shrink-0 items-center gap-4 border-t border-player-border bg-player-bg px-5 text-player-fg"
  aria-label="Player"
>
  <div class="flex items-center gap-1">
    <button
      type="button"
      class={ctrl}
      title={t("player.restart")}
      disabled={!ready}
      onclick={() => player.stop()}
    >
      <IconPlayerSkipBack size={18} stroke={1.75} />
    </button>
    <button
      type="button"
      class="grid h-10 w-10 place-items-center rounded-pill bg-player-play text-brand-on transition-transform duration-fast ease-out hover:scale-105 disabled:opacity-60"
      title={player.playing ? t("player.pause") : t("player.play")}
      aria-label={player.playing ? t("player.pause") : t("player.play")}
      disabled={!ready}
      onclick={() => player.togglePlay()}
    >
      {#if player.playing}
        <IconPlayerPauseFilled size={20} />
      {:else}
        <IconPlayerPlayFilled size={20} />
      {/if}
    </button>
    <button
      type="button"
      class="{ctrl} {loopOn ? 'text-player-progress' : ''}"
      title={loopOn ? t("player.clearLoop") : t("player.loopMeasure")}
      aria-pressed={loopOn}
      disabled={!ready}
      onclick={() =>
        loopOn ? player.clearLoop() : player.markLoop("a").then(() => player.markLoop("b"))}
    >
      <IconRepeat size={18} stroke={1.75} />
    </button>
    <button
      type="button"
      class="{ctrl} {player.metronome ? 'text-player-progress' : ''}"
      title={t("player.metronome")}
      aria-pressed={player.metronome}
      disabled={!ready}
      onclick={() => player.toggleMetronome()}
    >
      <IconMetronome size={18} stroke={1.75} />
    </button>
  </div>

  <div class="flex min-w-0 flex-1 items-center gap-3">
    <span class="tabular w-12 text-right text-xs opacity-70">{formatTime(elapsedMs)}</span>
    <div
      class="group relative h-4 flex-1 cursor-pointer"
      role="slider"
      tabindex="0"
      aria-label={t("player.position")}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(fraction * 100)}
      onpointerdown={ready ? seekFromPointer : undefined}
      onkeydown={(e) => {
        const step = player.ppq * 4;
        if (e.key === "ArrowRight") void player.seek(player.tick + step);
        if (e.key === "ArrowLeft") void player.seek(player.tick - step);
      }}
    >
      <div class="absolute inset-x-0 top-1.5 h-1 overflow-hidden rounded-pill bg-player-track">
        {#if loopOn && player.durationTicks}
          <div
            class="absolute h-full bg-player-fg/25"
            style="left: {((player.loopA ?? 0) / player.durationTicks) *
              100}%; width: {(((player.loopB ?? 0) - (player.loopA ?? 0)) / player.durationTicks) *
              100}%"
          ></div>
        {/if}
        <div class="h-full rounded-pill bg-player-progress" style="width: {fraction * 100}%"></div>
      </div>
    </div>
    <span class="tabular w-12 text-xs opacity-70">{formatTime(totalMs)}</span>
  </div>

  <button
    type="button"
    class="w-56 truncate text-right text-sm opacity-80 hover:opacity-100"
    onclick={() => router.go(player.mode === "chart" ? "chart" : "player")}
  >
    {#if player.countingIn}
      {t("player.countingIn")}
    {:else}
      {player.title ?? t("player.noScore")}
    {/if}
  </button>
</footer>
