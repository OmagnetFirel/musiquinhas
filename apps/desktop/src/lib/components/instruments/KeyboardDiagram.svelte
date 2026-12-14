<script lang="ts">
  import type { KeyNote } from "../../ipc";
  import { isBlack, midiLabel } from "../../theory/music";
  import { t } from "../../i18n";

  interface Props {
    notes: KeyNote[];
    /** Inclusive MIDI range shown (kept stable across chords so the hands visibly move). */
    from: number;
    to: number;
    label: string;
  }
  let { notes, from, to, label }: Props = $props();

  const W = 22;
  const H = 104;
  const BW = 14;
  const BH = 64;

  const lo = $derived(isBlack(from) ? from - 1 : from);
  const hi = $derived(isBlack(to) ? to + 1 : to);
  const range = $derived(Array.from({ length: hi - lo + 1 }, (_, i) => lo + i));
  const whites = $derived(range.filter((m) => !isBlack(m)));
  const blacks = $derived(range.filter((m) => isBlack(m)));
  const byMidi = $derived(new Map(notes.map((n) => [n.midi, n])));
  const xOf = (m: number) => whites.indexOf(m) * W;
  const blackX = (m: number) => xOf(m - 1) + W - BW / 2;

  const color = (n: KeyNote) => (n.hand === "left" ? "var(--accent-brass)" : "var(--brand)");

  function fill(m: number): string {
    const n = byMidi.get(m);
    if (!n) return isBlack(m) ? "var(--ink)" : "var(--surface-0)";
    return isBlack(m) ? color(n) : `color-mix(in srgb, ${color(n)} 30%, var(--surface-0))`;
  }

  function title(n: KeyNote): string {
    return `${n.name} · ${t(n.hand === "left" ? "harmony.left" : "harmony.right")} · ${t(
      "harmony.finger",
      { n: n.finger },
    )}`;
  }
</script>

<svg
  viewBox="-1 -1 {whites.length * W + 2} {H + 2}"
  class="keyboard block w-full select-none"
  role="img"
  aria-label={label}
>
  {#each whites as m (m)}
    {@const n = byMidi.get(m)}
    <g>
      {#if n}<title>{title(n)}</title>{/if}
      <rect
        x={xOf(m)}
        y="0"
        width={W}
        height={H}
        rx="3"
        fill={fill(m)}
        stroke={n ? color(n) : "var(--border)"}
        stroke-width={n ? 1.5 : 1}
      />
      {#if n}
        <circle cx={xOf(m) + W / 2} cy={H - 30} r="8" fill={color(n)} />
        <text
          x={xOf(m) + W / 2}
          y={H - 26.5}
          text-anchor="middle"
          font-size="10"
          font-weight="700"
          fill="var(--on-brand)">{n.finger}</text
        >
        <text
          x={xOf(m) + W / 2}
          y={H - 8}
          text-anchor="middle"
          font-size="8.5"
          font-weight="600"
          fill="var(--ink)">{n.name}</text
        >
      {:else if m % 12 === 0}
        <text
          x={xOf(m) + W / 2}
          y={H - 8}
          text-anchor="middle"
          font-size="8"
          fill="var(--ink-muted)">{midiLabel(m)}{Math.floor(m / 12) - 1}</text
        >
      {/if}
    </g>
  {/each}
  {#each blacks as m (m)}
    {@const n = byMidi.get(m)}
    <g>
      {#if n}<title>{title(n)}</title>{/if}
      <rect x={blackX(m)} y="0" width={BW} height={BH} rx="2" fill={fill(m)} />
      {#if n}
        <circle cx={blackX(m) + BW / 2} cy={BH - 12} r="6.5" fill="var(--surface-0)" />
        <text
          x={blackX(m) + BW / 2}
          y={BH - 8.8}
          text-anchor="middle"
          font-size="9"
          font-weight="700"
          fill="var(--ink)">{n.finger}</text
        >
      {/if}
    </g>
  {/each}
</svg>

<style>
  .keyboard rect {
    transition:
      fill 160ms ease-out,
      stroke 160ms ease-out;
  }
  @media (prefers-reduced-motion: reduce) {
    .keyboard rect {
      transition: none;
    }
  }
</style>
