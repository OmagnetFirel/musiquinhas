<script lang="ts">
  import IconPlayerPlay from "@tabler/icons-svelte/icons/player-play";
  import Button from "../Button.svelte";
  import Toggle from "../Toggle.svelte";
  import Frame from "./Frame.svelte";
  import FunctionChip from "./FunctionChip.svelte";
  import { t } from "../../i18n";
  import {
    CIRCLE,
    FUNCTION_LABEL,
    harmonicField,
    keyTonic,
    midiLabel,
    prettyChord,
  } from "../../theory/music";
  import { chordSequence, harmonic, play, schedule } from "../../theory/audio";

  let { props }: { props: Record<string, string> } = $props();

  let key = $state("C");
  let tetrads = $state(false);
  $effect(() => {
    key = props.tom ?? "C";
    tetrads = props.tetrades === "sim";
  });
  const program = $derived(Number(props.instrumento ?? 0) || 0);
  const field = $derived(harmonicField(keyTonic(key), tetrads));
  let active = $state<number | null>(null);
  let cancel: (() => void) | null = null;

  function chord(i: number) {
    cancel?.();
    void play(harmonic(field[i]!.notes), program);
    active = i;
    setTimeout(() => {
      if (active === i) active = null;
    }, 900);
  }

  function all() {
    cancel?.();
    const { notes, starts } = chordSequence(
      field.map((d) => d.notes),
      100,
      2,
    );
    void play(notes, program);
    cancel = schedule(
      starts,
      starts.at(-1)! + 1300,
      (i) => (active = i),
      () => (active = null),
    );
  }

  $effect(() => () => cancel?.());
</script>

<Frame caption={props.legenda}>
  <div class="mb-4 flex flex-wrap items-end gap-3">
    <label class="flex flex-col gap-1 text-xs text-ink-muted">
      {t("theory.key")}
      <select
        class="h-9 rounded-input border border-input-border bg-input-bg px-2 text-sm text-ink"
        bind:value={key}
      >
        {#each CIRCLE as k (k.major)}<option value={k.major}>{prettyChord(k.major)} maior</option
          >{/each}
      </select>
    </label>
    <Toggle pressed={tetrads} onclick={() => (tetrads = !tetrads)}>{t("theory.tetrads")}</Toggle>
    <Button onclick={all}><IconPlayerPlay size={16} stroke={1.75} />{t("theory.playField")}</Button>
  </div>
  <ol class="grid grid-cols-2 gap-2 sm:grid-cols-4 lg:grid-cols-7">
    {#each field as d, i (d.n)}
      <li class="flex flex-col items-start gap-1 rounded-input bg-surface-0 p-2">
        <FunctionChip
          symbol={prettyChord(d.symbol)}
          roman={d.roman}
          fn={d.fn}
          active={active === i}
          onclick={() => chord(i)}
          title={t("theory.playChord")}
        />
        <span class="text-xs text-ink-2">{FUNCTION_LABEL[d.fn]}</span>
        <span class="text-xs text-ink-muted">{d.notes.map(midiLabel).join(" · ")}</span>
      </li>
    {/each}
  </ol>
</Frame>
