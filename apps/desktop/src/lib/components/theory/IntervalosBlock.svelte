<script lang="ts">
  import IconDice from "@tabler/icons-svelte/icons/dice-3";
  import IconRepeat from "@tabler/icons-svelte/icons/repeat";
  import Button from "../Button.svelte";
  import Frame from "./Frame.svelte";
  import Keyboard from "./Keyboard.svelte";
  import { t } from "../../i18n";
  import { INTERVALS, above, noteLabel, parseNote, type Interval } from "../../theory/music";
  import { harmonic, melodic, play } from "../../theory/audio";

  let { props }: { props: Record<string, string> } = $props();

  const root = $derived(parseNote(props.raiz ?? "C4") ?? parseNote("C4")!);
  const list = $derived.by(() => {
    const wanted = (props.lista ?? "").split(/\s+/).filter(Boolean);
    return wanted.length ? INTERVALS.filter((i) => wanted.includes(i.short)) : INTERVALS;
  });
  const mode = $derived(props.modo ?? "ambos");
  const program = $derived(Number(props.instrumento ?? 0) || 0);

  let current = $state<Interval | null>(null);
  const top = $derived(current ? above(root, current) : null);
  const marks = $derived(
    new Map<number, "brand">(
      top
        ? [
            [root.midi, "brand"],
            [top.midi, "brand"],
          ]
        : [[root.midi, "brand"]],
    ),
  );

  /** Melodic (one then the other), then harmonic (together). */
  function sound(iv: Interval) {
    const hi = above(root, iv).midi;
    void play(
      [...melodic([root.midi, hi], 600, 560), ...harmonic([root.midi, hi], 1300, 1300)],
      program,
    );
  }

  function listen(iv: Interval) {
    current = iv;
    sound(iv);
  }

  // Guessing game: feedback always with an icon and a label, never color alone.
  let quiz = $state<Interval | null>(null);
  let answer = $state<{ ok: boolean; guess: Interval } | null>(null);
  let score = $state({ right: 0, total: 0 });

  function newChallenge() {
    const pool = list.filter((i) => i.short !== quiz?.short);
    quiz = pool[Math.floor(Math.random() * pool.length)] ?? list[0]!;
    answer = null;
    current = null;
    sound(quiz);
  }

  function guess(iv: Interval) {
    if (!quiz || answer) return;
    // Compare by name: `$state` wraps the drawn interval in a proxy.
    const ok = iv.short === quiz.short;
    answer = { ok, guess: iv };
    score = { right: score.right + (ok ? 1 : 0), total: score.total + 1 };
    current = quiz;
  }
</script>

<Frame caption={props.legenda}>
  <div class="mb-3">
    <Keyboard
      from={Math.floor(root.midi / 12) * 12}
      to={Math.floor(root.midi / 12) * 12 + 23}
      {marks}
      label={t("theory.keyboard")}
    />
    <p class="tabular mt-2 text-sm text-ink-2" aria-live="polite">
      {#if current && top}
        <strong class="text-ink">{current.name}</strong> · {noteLabel(root)} → {noteLabel(top)} ·
        {t("theory.semitones", { n: current.semitones })}
      {:else}
        {t("theory.from", { note: noteLabel(root, true) })}
      {/if}
    </p>
  </div>

  {#if mode !== "adivinhar"}
    <div
      class="grid grid-cols-3 gap-2 sm:grid-cols-4 md:grid-cols-6"
      role="group"
      aria-label={t("theory.intervals")}
    >
      {#each list as iv (iv.short)}
        <button
          type="button"
          class="rounded-input border px-2 py-1.5 text-left transition-colors duration-fast {current?.short ===
            iv.short && !quiz
            ? 'border-brand bg-nav-active-bg'
            : 'border-border bg-surface-0 hover:bg-surface-2'}"
          onclick={() => listen(iv)}
          title={iv.name}
        >
          <span class="block text-sm font-semibold text-ink">{iv.short}</span>
          <span class="block truncate text-xs text-ink-muted">{iv.name}</span>
        </button>
      {/each}
    </div>
  {/if}

  {#if mode !== "ouvir"}
    <div class="mt-4 border-t border-border pt-4">
      <div class="flex flex-wrap items-center gap-3">
        <Button variant="primary" onclick={newChallenge}>
          <IconDice size={16} stroke={1.75} />{t("theory.newChallenge")}
        </Button>
        {#if quiz}
          <Button variant="ghost" onclick={() => quiz && sound(quiz)}>
            <IconRepeat size={16} stroke={1.75} />{t("theory.again")}
          </Button>
        {/if}
        {#if score.total}
          <span class="tabular ml-auto text-sm text-ink-2">
            {t("theory.score", { right: score.right, total: score.total })}
          </span>
        {/if}
      </div>
      {#if quiz}
        <p class="mt-3 text-sm text-ink-2">{t("theory.whichInterval")}</p>
        <div class="mt-2 flex flex-wrap gap-2">
          {#each list as iv (iv.short)}
            <button
              type="button"
              class="rounded-pill border border-border bg-surface-0 px-3 py-1 text-sm text-ink hover:bg-surface-2 disabled:opacity-60"
              disabled={!!answer}
              onclick={() => guess(iv)}>{iv.short}</button
            >
          {/each}
        </div>
        {#if answer}
          <p
            class="mt-3 inline-block rounded-pill px-3 py-1 text-sm font-medium {answer.ok
              ? 'bg-chip-good-bg text-chip-good-fg'
              : 'bg-btn-danger-bg text-btn-danger-fg'}"
            aria-live="polite"
          >
            {#if answer.ok}
              ✓ {t("theory.right", { name: quiz.name })}
            {:else}
              ✕ {t("theory.wrong", { name: quiz.name, guess: answer.guess.name })}
            {/if}
          </p>
        {/if}
      {/if}
    </div>
  {/if}
</Frame>
