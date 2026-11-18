<script lang="ts">
  import type { HarmonicFunction } from "../../music/chords";
  import { functionStyle } from "../../music/chords";

  interface Props {
    symbol: string;
    roman?: string;
    fn: HarmonicFunction | null;
    active?: boolean;
    onclick?: () => void;
    title?: string;
  }
  let { symbol, roman, fn, active = false, onclick, title }: Props = $props();
</script>

<!-- The color is never the only cue: the chord name and its degree are always written. -->
<button
  type="button"
  class="chip relative inline-flex items-baseline gap-1 rounded-input border-[1.5px] px-2.5 py-1 text-sm font-medium text-ink {active
    ? 'is-active'
    : ''}"
  style={functionStyle(fn, "diatonic")}
  {onclick}
  {title}
  aria-pressed={active}
>
  <span>{symbol}</span>
  {#if roman}<span class="text-xs text-ink-2">· {roman}</span>{/if}
</button>

<style>
  .chip {
    isolation: isolate;
    border-color: var(--fn);
    transition: box-shadow var(--dur-fast, 150ms) ease-out;
  }
  .chip::before {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background: var(--fn);
    opacity: var(--fn-highlight-opacity);
    z-index: -1;
  }
  .chip.is-active {
    box-shadow:
      0 0 0 2px var(--surface-0),
      0 0 0 4px var(--brand);
  }
</style>
