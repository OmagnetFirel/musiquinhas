<script lang="ts">
  import type { HarmonicFunction } from "../../music/chords";
  import { isBlack, midiLabel } from "../../theory/music";

  interface Props {
    /** Inclusive MIDI range; snapped outward to white keys. */
    from: number;
    to: number;
    /** Highlighted keys with their color: a harmonic function or the brand color. */
    marks?: Map<number, HarmonicFunction | "brand">;
    /** Name every white key (otherwise only C and the marked keys). */
    labels?: boolean;
    /** Keys sounding right now (brief brand flash). */
    sounding?: ReadonlySet<number>;
    onpress?: (midi: number) => void;
    label: string;
  }
  let {
    from,
    to,
    marks = new Map(),
    labels = false,
    sounding = new Set(),
    onpress,
    label,
  }: Props = $props();

  const W = 24;
  const H = 96;
  const BW = 15;
  const BH = 60;

  const lo = $derived(isBlack(from) ? from - 1 : from);
  const hi = $derived(isBlack(to) ? to + 1 : to);
  const whites = $derived(
    Array.from({ length: hi - lo + 1 }, (_, i) => lo + i).filter((m) => !isBlack(m)),
  );
  const blacks = $derived(
    Array.from({ length: hi - lo + 1 }, (_, i) => lo + i).filter((m) => isBlack(m)),
  );
  const xOf = (m: number) => whites.indexOf(m) * W;
  /** A black key sits on the line after the white key below it. */
  const blackX = (m: number) => xOf(m - 1) + W - BW / 2;

  function fill(m: number): string {
    if (sounding.has(m)) return "var(--brand)";
    const f = marks.get(m);
    if (!f) return isBlack(m) ? "var(--ink)" : "var(--surface-0)";
    const c = f === "brand" ? "var(--brand)" : `var(--fn-${f})`;
    return isBlack(m) ? c : `color-mix(in srgb, ${c} 38%, var(--surface-0))`;
  }

  function key(e: KeyboardEvent, m: number) {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      onpress?.(m);
    }
  }
</script>

<svg
  viewBox="-1 -1 {whites.length * W + 2} {H + 2}"
  class="keyboard block w-full select-none"
  style="max-width: {whites.length * 34}px"
  role="group"
  aria-label={label}
>
  {#each whites as m (m)}
    {@const named = labels || marks.has(m) || m % 12 === 0}
    <g
      role="button"
      tabindex={onpress ? 0 : -1}
      aria-label={midiLabel(m) + Math.floor(m / 12 - 1)}
      class={onpress ? "cursor-pointer" : ""}
      onclick={() => onpress?.(m)}
      onkeydown={(e) => key(e, m)}
    >
      <rect
        x={xOf(m)}
        y="0"
        width={W}
        height={H}
        rx="3"
        fill={fill(m)}
        stroke="var(--border)"
        stroke-width="1"
      />
      {#if named}
        <text
          x={xOf(m) + W / 2}
          y={H - 8}
          text-anchor="middle"
          font-size="8.5"
          fill={marks.has(m) ? "var(--ink)" : "var(--ink-muted)"}
          font-weight={marks.has(m) ? 600 : 400}>{midiLabel(m)}</text
        >
      {/if}
    </g>
  {/each}
  {#each blacks as m (m)}
    <g
      role="button"
      tabindex={onpress ? 0 : -1}
      aria-label={midiLabel(m) + Math.floor(m / 12 - 1)}
      class={onpress ? "cursor-pointer" : ""}
      onclick={() => onpress?.(m)}
      onkeydown={(e) => key(e, m)}
    >
      <rect x={blackX(m)} y="0" width={BW} height={BH} rx="2" fill={fill(m)} />
      {#if marks.has(m)}
        <circle cx={blackX(m) + BW / 2} cy={BH - 9} r="3.5" fill="var(--surface-0)" />
      {/if}
    </g>
  {/each}
</svg>

<style>
  .keyboard rect {
    transition: fill 120ms ease-out;
  }
  .keyboard g:focus-visible {
    outline: none;
  }
  .keyboard g:focus-visible rect {
    stroke: var(--focus-ring);
    stroke-width: 2;
  }
</style>
