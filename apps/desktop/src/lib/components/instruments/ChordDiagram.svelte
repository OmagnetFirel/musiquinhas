<script lang="ts">
  /**
   * Draws how to play a chord, by diagram kind. A new instrument adds a branch here and
   * its own drawing component (docs/adr/0024).
   */
  import type { ChordDiagram } from "../../ipc";
  import KeyboardDiagram from "./KeyboardDiagram.svelte";

  interface Props {
    diagram: ChordDiagram;
    /** Visible MIDI range for keyboards (stable across the piece). */
    range: [number, number];
    label: string;
  }
  let { diagram, range, label }: Props = $props();
</script>

{#if diagram.kind === "keyboard"}
  <KeyboardDiagram notes={diagram.notes} from={range[0]} to={range[1]} {label} />
{/if}
