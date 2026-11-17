<script lang="ts">
  import { tick as domTick } from "svelte";
  import { player } from "../player.svelte";
  import { entryAt, nextOnset, onsetAt } from "../verovio/timemap";

  const SCALE = 40; // Verovio scale (%): page units = px * 100 / SCALE

  let container: HTMLDivElement | undefined = $state();
  let cursor: HTMLDivElement | undefined = $state();

  /** Geometry per timeline entry (only meaningful for entries with onsets). */
  interface Geo {
    x: number;
    top: number;
    height: number;
    system: number;
  }
  let geo: (Geo | null)[] = [];
  let systems: Element[] = [];
  let highlighted: Element[] = [];
  // Verovio (svgHtml5) puts element ids in `data-id`; index them once per render.
  let byId = new Map<string, Element>();
  let lastEntry = -2;
  let lastSystem = -1;

  const reducedMotion =
    typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  // Re-render when the available width changes meaningfully.
  $effect(() => {
    if (!container) return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let lastWidth = 0;
    const ro = new ResizeObserver(([entry]) => {
      const w = Math.floor(entry?.contentRect.width ?? 0);
      if (w < 200 || Math.abs(w - lastWidth) < 40) return;
      const first = lastWidth === 0;
      lastWidth = w;
      clearTimeout(timer);
      timer = setTimeout(
        () => void player.render(Math.round((w * 100) / SCALE), first),
        first ? 0 : 200,
      );
    });
    ro.observe(container);
    return () => {
      ro.disconnect();
      clearTimeout(timer);
    };
  });

  // Measure note/system positions whenever the engraving or timeline changes.
  $effect(() => {
    const pages = player.pages;
    const timeline = player.timeline;
    if (!container || !timeline || pages.some((p) => !p)) return;
    void domTick().then(measure);
  });

  function measure(): void {
    const timeline = player.timeline;
    if (!container || !timeline) return;
    const origin = container.getBoundingClientRect();
    byId = new Map(
      Array.from(container.querySelectorAll("[data-id]"), (el): [string, Element] => [
        el.getAttribute("data-id") ?? "",
        el,
      ]),
    );
    systems = Array.from(container.querySelectorAll("g.system"));
    const sysRects = systems.map((s) => s.getBoundingClientRect());
    geo = timeline.entries.map((e) => {
      const id = e.on[0];
      if (!id) return null;
      const el = byId.get(id);
      if (!el) return null;
      const head = el.querySelector(".notehead") ?? el;
      const r = head.getBoundingClientRect();
      const sys = el.closest("g.system");
      const si = sys ? systems.indexOf(sys) : -1;
      const sr = sysRects[si] ?? r;
      return {
        x: r.left + r.width / 2 - origin.left,
        top: sr.top - origin.top - 8,
        height: sr.height + 16,
        system: si,
      };
    });
    lastEntry = -2;
  }

  function setHighlight(ids: string[]): void {
    for (const el of highlighted) el.classList.remove("is-playing");
    highlighted = [];
    for (const id of ids) {
      const el = byId.get(id);
      if (el) {
        el.classList.add("is-playing");
        highlighted.push(el);
      }
    }
  }

  function scrollToSystem(si: number): void {
    const sys = systems[si];
    const scroller = container?.closest("[data-scroll]");
    if (!sys || !scroller) return;
    const r = sys.getBoundingClientRect();
    const v = scroller.getBoundingClientRect();
    if (r.top < v.top + 24 || r.bottom > v.bottom - 24) {
      scroller.scrollBy({
        top: r.top - v.top - v.height * 0.25,
        behavior: reducedMotion ? "auto" : "smooth",
      });
    }
  }

  // Animation loop: interpolated cursor + highlighted notes.
  $effect(() => {
    let raf = 0;
    const frame = (now: number) => {
      raf = requestAnimationFrame(frame);
      const timeline = player.timeline;
      if (!timeline || !cursor || !geo.length) return;
      const q = player.estimateTick(now) / player.ppq;
      const entries = timeline.entries;

      const k = entryAt(entries, q);
      if (k !== lastEntry) {
        lastEntry = k;
        setHighlight(k >= 0 && (player.playing || player.tick > 0) ? entries[k]!.active : []);
      }

      const i = Math.max(onsetAt(entries, q), nextOnset(entries, -1));
      const g = geo[i];
      if (!g) {
        cursor.style.opacity = "0";
        return;
      }
      let x = g.x;
      const j = nextOnset(entries, i);
      const n = j >= 0 ? geo[j] : null;
      if (n && n.system === g.system && q > entries[i]!.q) {
        const f = Math.min(1, (q - entries[i]!.q) / (entries[j]!.q - entries[i]!.q));
        x = g.x + (n.x - g.x) * f;
      }
      cursor.style.opacity = "1";
      cursor.style.transform = `translate(${x - 1}px, ${g.top}px)`;
      cursor.style.height = `${g.height}px`;

      if (g.system !== lastSystem) {
        lastSystem = g.system;
        if (player.playing) scrollToSystem(g.system);
      }
    };
    raf = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(raf);
  });

  function onClick(e: MouseEvent): void {
    const target = e.target as Element | null;
    const note = target?.closest("g.note, g.chord, g.rest");
    const ids = note
      ? [note, ...Array.from(note.querySelectorAll("g.note"))].map(
          (n) => n.getAttribute("data-id") ?? "",
        )
      : [];
    for (const id of ids) {
      const q = player.timeline?.firstOnset.get(id);
      if (q !== undefined) {
        void player.seekQ(q);
        return;
      }
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div bind:this={container} class="score relative" onclick={onClick}>
  {#each player.pages as svg, i (i)}
    <div
      class="page mb-6 overflow-hidden rounded-card border border-border bg-surface-0 px-2 py-4 shadow-card"
    >
      {#if svg}
        <!-- Verovio output for the user's own file, rendered locally. -->
        <!-- eslint-disable-next-line svelte/no-at-html-tags -->
        {@html svg}
      {:else}
        <div class="h-96 animate-pulse rounded-card bg-surface-1"></div>
      {/if}
    </div>
  {/each}
  <div
    bind:this={cursor}
    class="cursor pointer-events-none absolute top-0 left-0 w-0.5 rounded-pill bg-brand opacity-0"
    aria-hidden="true"
  ></div>
</div>

<style>
  .score :global(svg) {
    display: block;
    width: 100%;
    height: auto;
    color: var(--ink);
    fill: currentColor;
  }
  .score :global(g.note),
  .score :global(g.rest) {
    cursor: pointer;
  }
  .score :global(g.is-playing) {
    color: var(--brand);
  }
  .cursor {
    will-change: transform;
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--brand) 18%, transparent);
  }
</style>
