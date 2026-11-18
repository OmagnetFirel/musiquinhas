<script lang="ts">
  import IconPlayerPlay from "@tabler/icons-svelte/icons/player-play";
  import Button from "../Button.svelte";
  import Frame from "./Frame.svelte";
  import { t } from "../../i18n";
  import {
    CIRCLE,
    FUNCTION_LABEL,
    circleFunctions,
    functionOfRoman,
    keyTonic,
    minorTriad,
    prettyChord,
    progression,
  } from "../../theory/music";
  import { chordSequence, harmonic, play, schedule } from "../../theory/audio";

  let { props }: { props: Record<string, string> } = $props();

  let selected = $state(0);
  $effect(() => {
    const i = CIRCLE.findIndex((c) => c.major === (props.tom ?? "C"));
    selected = i < 0 ? 0 : i;
  });
  const fns = $derived(circleFunctions(selected));
  let active = $state<string | null>(null);

  const R = 150;
  const R_MID = 102;
  const R_IN = 62;
  const STEP = (Math.PI * 2) / 12;

  function arc(i: number, r0: number, r1: number): string {
    const a0 = (i - 0.5) * STEP - Math.PI / 2;
    const a1 = (i + 0.5) * STEP - Math.PI / 2;
    const p = (r: number, a: number) =>
      `${(r * Math.cos(a)).toFixed(2)} ${(r * Math.sin(a)).toFixed(2)}`;
    return `M ${p(r1, a0)} A ${r1} ${r1} 0 0 1 ${p(r1, a1)} L ${p(r0, a1)} A ${r0} ${r0} 0 0 0 ${p(r0, a0)} Z`;
  }
  const at = (i: number, r: number) => {
    const a = i * STEP - Math.PI / 2;
    return { x: r * Math.cos(a), y: r * Math.sin(a) };
  };

  const pretty = prettyChord;

  function style(roman: string | null): string {
    const fn = roman ? functionOfRoman(roman) : null;
    return fn
      ? `fill: color-mix(in srgb, var(--fn-${fn}) calc(var(--fn-highlight-opacity) * 200%), var(--surface-0)); stroke: var(--fn-${fn});`
      : "fill: var(--surface-1); stroke: var(--border);";
  }

  function pressMajor(i: number) {
    selected = i;
    const r = keyTonic(CIRCLE[i]!.major).midi;
    void play(harmonic([r, r + 4, r + 7]));
    flash(`M${i}`);
  }
  /** The inner segment names its chord in the selected key: vii° is diminished, not minor. */
  const innerName = (i: number) =>
    fns.inner[i] === "vii°" ? `${CIRCLE[i]!.minor.replace(/m$/, "")}°` : CIRCLE[i]!.minor;

  function pressMinor(i: number) {
    const triad = minorTriad(CIRCLE[i]!.minor);
    if (fns.inner[i] === "vii°") triad[2] = triad[2]! - 1;
    void play(harmonic(triad));
    flash(`m${i}`);
  }
  function flash(id: string) {
    active = id;
    setTimeout(() => active === id && (active = null), 700);
  }

  /** I – IV – V – I in the selected key, lighting each segment as it sounds. */
  function cadence() {
    const prog = progression(keyTonic(CIRCLE[selected]!.major), "I IV V7 I");
    const { notes, starts } = chordSequence(
      prog.map((d) => d.notes),
      96,
      2,
    );
    void play(notes);
    const ids = [0, -1, 1, 0].map((d) => `M${(selected + d + 12) % 12}`);
    schedule(
      starts,
      starts.at(-1)! + 1300,
      (i) => (active = ids[i]!),
      () => (active = null),
    );
  }

  const accidentals = (n: number) =>
    n === 0
      ? t("theory.noAccidentals")
      : t(n > 0 ? "theory.sharps" : "theory.flats", { n: Math.abs(n) });
</script>

<Frame caption={props.legenda}>
  <div class="flex flex-wrap items-center gap-6">
    <svg
      viewBox="-155 -155 310 310"
      class="circle w-full max-w-[360px]"
      role="group"
      aria-label={t("theory.circle")}
    >
      {#each CIRCLE as k, i (k.major)}
        {@const ro = fns.outer[i] ?? null}
        {@const ri = fns.inner[i] ?? null}
        <g
          role="button"
          tabindex="0"
          aria-label={`${pretty(k.major)} maior${ro ? `, ${ro}` : ""}`}
          onclick={() => pressMajor(i)}
          onkeydown={(e) =>
            (e.key === "Enter" || e.key === " ") && (e.preventDefault(), pressMajor(i))}
          class="cursor-pointer"
        >
          <path
            d={arc(i, R_MID, R)}
            style={style(ro)}
            stroke-width={i === selected ? 2.5 : 1}
            class={active === `M${i}` ? "lit" : ""}
          />
          <text x={at(i, 126).x} y={at(i, 126).y + 1} class="major">{pretty(k.major)}</text>
          {#if ro}<text x={at(i, 126).x} y={at(i, 126).y + 14} class="roman">{ro}</text>{/if}
        </g>
        <g
          role="button"
          tabindex="0"
          aria-label={`${pretty(innerName(i))}${ri ? `, ${ri}` : ""}`}
          onclick={() => pressMinor(i)}
          onkeydown={(e) =>
            (e.key === "Enter" || e.key === " ") && (e.preventDefault(), pressMinor(i))}
          class="cursor-pointer"
        >
          <path d={arc(i, R_IN, R_MID)} style={style(ri)} class={active === `m${i}` ? "lit" : ""} />
          <text x={at(i, 82).x} y={at(i, 82).y - 1} class="minor">{pretty(innerName(i))}</text>
          {#if ri}<text x={at(i, 82).x} y={at(i, 82).y + 10} class="roman">{ri}</text>{/if}
        </g>
      {/each}
      <text x="0" y="-4" class="center">{pretty(CIRCLE[selected]!.major)} maior</text>
      <text x="0" y="13" class="center-sub">{accidentals(CIRCLE[selected]!.accidentals)}</text>
    </svg>

    <div class="min-w-48 flex-1 text-sm text-ink-2">
      <p class="mb-3">{t("theory.circleHint")}</p>
      <ul class="mb-4 space-y-1.5">
        {#each ["tonic", "subdominant", "dominant"] as const as fn (fn)}
          <li class="flex items-center gap-2">
            <span
              class="legend inline-block size-3.5 rounded-[3px] border-[1.5px]"
              style="--fn: var(--fn-{fn})"
            ></span>
            <span class="text-ink">{FUNCTION_LABEL[fn]}</span>
            <span class="text-ink-muted">
              {fn === "tonic" ? "I · iii · vi" : fn === "subdominant" ? "ii · IV" : "V · vii°"}
            </span>
          </li>
        {/each}
      </ul>
      <Button onclick={cadence}>
        <IconPlayerPlay size={16} stroke={1.75} />{t("theory.cadence")}
      </Button>
    </div>
  </div>
</Frame>

<style>
  .circle path {
    transition:
      fill 150ms ease-out,
      filter 150ms ease-out;
  }
  .circle path.lit {
    fill: var(--brand) !important;
  }
  .circle g:focus-visible {
    outline: none;
  }
  .circle g:focus-visible path {
    stroke: var(--focus-ring);
    stroke-width: 3;
  }
  .circle text {
    text-anchor: middle;
    dominant-baseline: middle;
    fill: var(--ink);
    pointer-events: none;
  }
  .major {
    font-size: 15px;
    font-weight: 600;
  }
  .minor {
    font-size: 11px;
  }
  .roman {
    font-size: 9.5px;
    fill: var(--ink-2) !important;
    font-weight: 600;
  }
  .center {
    font-family: "Fraunces Variable", serif;
    font-size: 16px;
    font-weight: 600;
  }
  .center-sub {
    font-size: 10px;
    fill: var(--ink-muted) !important;
  }
  .legend {
    border-color: var(--fn);
    background: color-mix(in srgb, var(--fn) 40%, transparent);
  }
</style>
