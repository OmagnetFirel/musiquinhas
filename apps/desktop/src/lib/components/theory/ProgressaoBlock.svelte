<script lang="ts">
  import IconPlayerPlay from "@tabler/icons-svelte/icons/player-play";
  import IconPlayerStop from "@tabler/icons-svelte/icons/player-stop";
  import Button from "../Button.svelte";
  import Frame from "./Frame.svelte";
  import FunctionChip from "./FunctionChip.svelte";
  import { t } from "../../i18n";
  import { keyTonic, prettyChord, progression } from "../../theory/music";
  import { chordSequence, harmonic, play, schedule, stop } from "../../theory/audio";

  let { props }: { props: Record<string, string> } = $props();

  const chords = $derived(progression(keyTonic(props.tom ?? "C"), props.graus ?? "I IV V I"));
  const bpm = $derived(Number(props.bpm ?? 90) || 90);
  const beats = $derived(Number(props.tempos ?? 2) || 2);
  const program = $derived(Number(props.instrumento ?? 0) || 0);

  let active = $state<number | null>(null);
  let playing = $state(false);
  let cancel: (() => void) | null = null;

  function toggle() {
    if (playing) {
      cancel?.();
      stop();
      active = null;
      playing = false;
      return;
    }
    const { notes, starts } = chordSequence(
      chords.map((d) => d.notes),
      bpm,
      beats,
    );
    void play(notes, program);
    playing = true;
    cancel = schedule(
      starts,
      starts.at(-1)! + (60_000 / bpm) * beats,
      (i) => (active = i),
      () => {
        active = null;
        playing = false;
      },
    );
  }

  function one(i: number) {
    void play(harmonic(chords[i]!.notes), program);
  }

  $effect(() => () => cancel?.());
</script>

<Frame caption={props.legenda}>
  <div class="flex flex-wrap items-center gap-2">
    {#each chords as d, i (i)}
      <FunctionChip
        symbol={prettyChord(d.symbol)}
        roman={d.roman}
        fn={d.fn}
        active={active === i}
        onclick={() => one(i)}
      />
      {#if i < chords.length - 1}<span class="text-ink-muted" aria-hidden="true">→</span>{/if}
    {/each}
  </div>
  <Button class="mt-3" onclick={toggle}>
    {#if playing}
      <IconPlayerStop size={16} stroke={1.75} />{t("theory.stop")}
    {:else}
      <IconPlayerPlay size={16} stroke={1.75} />{t("theory.listen")}
    {/if}
  </Button>
</Frame>
