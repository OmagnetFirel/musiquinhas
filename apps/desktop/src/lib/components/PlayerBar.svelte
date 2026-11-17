<script lang="ts">
  import IconPlayerPlayFilled from "@tabler/icons-svelte/icons/player-play-filled";
  import IconPlayerSkipBack from "@tabler/icons-svelte/icons/player-skip-back";
  import IconRepeat from "@tabler/icons-svelte/icons/repeat";
  import IconMetronome from "@tabler/icons-svelte/icons/metronome";
  import { t } from "../i18n";

  // Phase 0: visual shell only. Wired to the audio engine in phase 1.
  const ctrl =
    "grid h-9 w-9 place-items-center rounded-input text-player-fg/80 transition-colors duration-fast ease-out hover:bg-player-fg/10 hover:text-player-fg disabled:opacity-40";
</script>

<footer
  class="flex h-16 shrink-0 items-center gap-4 border-t border-player-border bg-player-bg px-5 text-player-fg"
  aria-label="Player"
>
  <div class="flex items-center gap-1">
    <button type="button" class={ctrl} title={t("player.restart")} disabled>
      <IconPlayerSkipBack size={18} stroke={1.75} />
    </button>
    <button
      type="button"
      class="grid h-10 w-10 place-items-center rounded-pill bg-player-play text-brand-on transition-transform duration-fast ease-out hover:scale-105 disabled:opacity-60"
      title={t("player.play")}
      disabled
    >
      <IconPlayerPlayFilled size={20} />
    </button>
    <button type="button" class={ctrl} title={t("player.loop")} disabled>
      <IconRepeat size={18} stroke={1.75} />
    </button>
    <button type="button" class={ctrl} title={t("player.metronome")} disabled>
      <IconMetronome size={18} stroke={1.75} />
    </button>
  </div>

  <div class="flex min-w-0 flex-1 items-center gap-3">
    <span class="tabular w-12 text-right text-xs opacity-70">0:00</span>
    <div class="h-1 flex-1 overflow-hidden rounded-pill bg-player-track">
      <div class="h-full w-0 rounded-pill bg-player-progress"></div>
    </div>
    <span class="tabular w-12 text-xs opacity-70">0:00</span>
  </div>

  <div class="w-48 truncate text-right text-sm opacity-70">{t("player.noScore")}</div>
</footer>
