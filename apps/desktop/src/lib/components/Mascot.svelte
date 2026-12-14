<script lang="ts">
  /**
   * Ária, the mascot (ADR 0021): reacts to the player and to practice judgements.
   * Pixel art drawn in code (mascot/art.ts) on a tiny canvas scaled up without smoothing.
   */
  import { H, W, makePixels, render, type Mood } from "../mascot/art";
  import { Brain, type Inputs } from "../mascot/brain";
  import { player } from "../player.svelte";
  import { practice } from "../practice.svelte";
  import { t } from "../i18n";

  interface Props {
    /** False while the screen is hidden: the animation stops. */
    active: boolean;
  }
  let { active }: Props = $props();

  const SCALE = 3;
  /** With reduced motion only this frame of each mood is shown: its most telling pose. */
  const STILL: Record<Mood, number> = {
    idle: 0,
    play: 2,
    listen: 0,
    sleep: 6,
    cheer: 3,
    yay: 2,
    oops: 2,
    wake: 1,
  };

  let canvas = $state<HTMLCanvasElement>();
  let mood = $state<Mood>("idle");
  let reduced = $state(matchMedia("(prefers-reduced-motion: reduce)").matches);
  const brain = new Brain(performance.now());
  const px = makePixels();
  let shown = "";

  function inputs(): Inputs {
    return {
      playing: player.playing,
      practicing: practice.running,
      counts: { ...practice.counts },
      hearing: practice.live?.pitch != null,
    };
  }

  function draw(): void {
    const ctx = canvas?.getContext("2d");
    if (!ctx) return;
    const frame = reduced ? STILL[brain.mood] : brain.frame;
    const key = `${brain.mood}:${frame}`;
    if (key === shown) return;
    shown = key;
    render(px, brain.mood, frame);
    const image = ctx.createImageData(W, H);
    image.data.set(px.data);
    ctx.putImageData(image, 0, 0);
    mood = brain.mood;
  }

  /** Two frames per beat while playing; a calm pace otherwise. */
  function frameMs(): number {
    if (brain.mood === "play") return Math.min(220, Math.max(80, 30_000 / (player.bpm || 120)));
    return brain.mood === "sleep" ? 220 : 125;
  }

  $effect(() => {
    const q = matchMedia("(prefers-reduced-motion: reduce)");
    const onChange = () => (reduced = q.matches);
    q.addEventListener("change", onChange);
    return () => q.removeEventListener("change", onChange);
  });

  // React at once to judgements and to play/stop, even between frames.
  $effect(() => {
    if (brain.update(inputs(), performance.now())) draw();
  });

  $effect(() => {
    if (!active || !canvas) return;
    void reduced;
    shown = "";
    draw();
    let timer: ReturnType<typeof setTimeout>;
    const step = () => {
      brain.update(inputs(), performance.now());
      brain.tick();
      draw();
      timer = setTimeout(step, frameMs());
    };
    timer = setTimeout(step, frameMs());
    return () => clearTimeout(timer);
  });

  function poke(): void {
    brain.poke(performance.now());
    draw();
  }
</script>

<button
  type="button"
  class="block w-full rounded-card border border-border bg-card-bg p-1 shadow-card"
  title="{t(`mascot.${mood}`)} · {t('mascot.hint')}"
  aria-label="{t(`mascot.${mood}`)}. {t('mascot.hint')}"
  onclick={poke}
>
  <canvas
    bind:this={canvas}
    width={W}
    height={H}
    class="mx-auto block h-auto max-w-full [image-rendering:pixelated]"
    style:width="{W * SCALE}px"
  ></canvas>
</button>
