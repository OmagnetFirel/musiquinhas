<script lang="ts">
  import IconPlayerPlay from "@tabler/icons-svelte/icons/player-play";
  import IconPlayerStop from "@tabler/icons-svelte/icons/player-stop";
  import Button from "../Button.svelte";
  import Frame from "./Frame.svelte";
  import { t } from "../../i18n";
  import { renderScore } from "../../verovio/client";
  import type { RawTimemapEntry } from "../../verovio/timemap";
  import { playMidi, schedule, stop } from "../../theory/audio";

  let { props, body }: { props: Record<string, string>; body: string } = $props();

  const channel = `lesson-${Math.random().toString(36).slice(2)}`;
  let svg = $state("");
  let error = $state<string | null>(null);
  let midi: string | null = null;
  let timemap: RawTimemapEntry[] = [];
  let host = $state<HTMLDivElement>();
  let playing = $state(false);
  let cancel: (() => void) | null = null;

  /** Verovio units → CSS px at this scale, so short examples are not stretched. */
  const PX_PER_UNIT = 1.4;

  $effect(() => {
    const data = body;
    error = null;
    renderScore(
      { data, pageWidth: 2400, scale: 45, transpose: 0, withMidi: true, snippet: true },
      {},
      channel,
    )
      .then((r) => {
        svg = r.pages[0] ?? "";
        midi = r.midi;
        timemap = r.timemap;
      })
      .catch((e: unknown) => {
        if (e instanceof DOMException && e.name === "AbortError") return;
        error = String(e instanceof Error ? e.message : e);
      });
  });

  $effect(() => {
    if (!svg || !host) return;
    const el = host.querySelector("svg");
    const vb = el?.getAttribute("viewBox")?.split(/\s+/).map(Number);
    if (el && vb && vb[2]) el.style.width = `min(100%, ${vb[2] * PX_PER_UNIT}px)`;
  });

  function mark(ids: string[] | undefined, on: boolean) {
    for (const id of ids ?? []) {
      host
        ?.querySelector(`[data-id="${CSS.escape(id.replace(/-rend\d+$/, ""))}"]`)
        ?.classList.toggle("is-playing", on);
    }
  }

  function clear() {
    host?.querySelectorAll(".is-playing").forEach((n) => n.classList.remove("is-playing"));
  }

  async function toggle() {
    if (playing) {
      cancel?.();
      stop();
      clear();
      playing = false;
      return;
    }
    if (!midi) return;
    playing = true;
    const len = await playMidi(midi, Number(props.instrumento ?? 0) || 0);
    const entries = timemap.filter((e) => e.on?.length || e.off?.length);
    const total = Math.max(len, ...entries.map((e) => e.tstamp ?? 0)) + 200;
    cancel = schedule(
      entries.map((e) => e.tstamp ?? 0),
      total,
      (i) => {
        mark(entries[i]!.off, false);
        mark(entries[i]!.on, true);
      },
      () => {
        clear();
        playing = false;
      },
    );
  }

  $effect(() => () => {
    cancel?.();
  });
</script>

<Frame caption={props.legenda}>
  {#if error}
    <p class="text-sm text-critical">✕ {t("theory.staffError")}: {error}</p>
  {:else}
    <div bind:this={host} class="staff min-h-16" aria-label={t("theory.staff")} role="img">
      <!-- eslint-disable-next-line svelte/no-at-html-tags -- Verovio SVG of the lesson's own example -->
      {@html svg}
    </div>
    <Button class="mt-3" disabled={!svg} onclick={toggle}>
      {#if playing}
        <IconPlayerStop size={16} stroke={1.75} />{t("theory.stop")}
      {:else}
        <IconPlayerPlay size={16} stroke={1.75} />{t("theory.listen")}
      {/if}
    </Button>
  {/if}
</Frame>

<style>
  .staff :global(svg) {
    display: block;
    height: auto;
    color: var(--ink);
    fill: currentColor;
  }
  .staff :global(.is-playing) {
    color: var(--brand);
  }
</style>
