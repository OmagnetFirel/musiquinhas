<script lang="ts">
  import IconPlayerPlay from "@tabler/icons-svelte/icons/player-play";
  import Button from "../Button.svelte";
  import Frame from "./Frame.svelte";
  import Keyboard from "./Keyboard.svelte";
  import { t } from "../../i18n";
  import { fnFromPt, parseNote } from "../../theory/music";
  import { harmonic, melodic, note, play } from "../../theory/audio";

  let { props }: { props: Record<string, string> } = $props();

  const notes = $derived(
    (props.notas ?? "")
      .split(/\s+/)
      .map(parseNote)
      .filter((n) => n !== null),
  );
  const midis = $derived(notes.map((n) => n.midi));
  const from = $derived(
    parseNote(props.de ?? "")?.midi ??
      (midis.length ? Math.floor(Math.min(...midis) / 12) * 12 : 60),
  );
  const to = $derived(
    parseNote(props.ate ?? "")?.midi ??
      (midis.length ? Math.floor(Math.max(...midis) / 12) * 12 + 11 : 83),
  );
  const fn = $derived(fnFromPt(props.funcao) ?? "brand");
  const marks = $derived(new Map(midis.map((m) => [m, fn] as const)));
  const program = $derived(Number(props.instrumento ?? 0) || 0);

  let sounding = $state(new Set<number>());
  function flash(keys: number[], at: number, ms: number) {
    setTimeout(() => (sounding = new Set([...sounding, ...keys])), at);
    setTimeout(() => (sounding = new Set([...sounding].filter((k) => !keys.includes(k)))), at + ms);
  }

  function press(m: number) {
    void play(note(m), program);
    flash([m], 0, 400);
  }

  function playAll() {
    const seq = melodic(midis, 450, 420);
    const together = midis.length > 1 ? harmonic(midis, 1200, midis.length * 450 + 150) : [];
    void play([...seq, ...together], program);
    midis.forEach((m, i) => flash([m], i * 450, 400));
    if (together.length) flash(midis, midis.length * 450 + 150, 1200);
  }
</script>

<Frame caption={props.legenda}>
  <Keyboard
    {from}
    {to}
    {marks}
    {sounding}
    labels={props.rotulos === "sim"}
    onpress={press}
    label={t("theory.keyboard")}
  />
  {#if midis.length}
    <Button class="mt-3" onclick={playAll}>
      <IconPlayerPlay size={16} stroke={1.75} />{t("theory.play")}
    </Button>
  {/if}
</Frame>
