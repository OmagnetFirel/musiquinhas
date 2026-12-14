<script lang="ts">
  import { tick as domTick } from "svelte";
  import { player } from "../player.svelte";
  import { entryAt, nextOnset, onsetAt } from "../verovio/timemap";
  import { baseId } from "../practice/notes";
  import { practice } from "../practice.svelte";
  import type { Verdict } from "../ipc";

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
  /** Bumped on every measure (new engraving or layout): practice marks re-measure. */
  let engraving = 0;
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
    engraving++;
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
      const el = byId.get(id) ?? byId.get(baseId(id));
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

  // Practice feedback: color + symbol on each judged note (never color alone).
  const MARK: Record<Verdict, { cls: string; sym: string; label: string }> = {
    hit: { cls: "pr-hit", sym: "✓", label: "certa" },
    early: { cls: "pr-timing", sym: "~", label: "adiantada" },
    late: { cls: "pr-timing", sym: "~", label: "atrasada" },
    wrong_pitch: { cls: "pr-wrong", sym: "✕", label: "errada" },
    missed: { cls: "pr-missed", sym: "–", label: "não tocada" },
  };
  let marks = $state<{ id: string; x: number; y: number; v: Verdict }[]>([]);
  // Marks are updated incrementally: a judgement must show up within a frame, however
  // many notes were judged before. Only changed notes touch the DOM, and note positions
  // are measured once per engraving (all reads before any class change, so the browser
  // lays out at most once).
  // Plain maps on purpose: bookkeeping for DOM writes, not state to render.
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  const applied = new Map<string, Verdict>();
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  const markPos = new Map<string, { x: number; y: number }>();
  let markedEngraving = -1;
  $effect(() => {
    // Read synchronously so the effect tracks every key (new judgements).
    const entries = Object.entries(practice.verdicts);
    void player.pages;
    if (!container) return;
    void domTick().then(() => syncMarks(entries));
  });

  function syncMarks(entries: [string, Verdict][]): void {
    if (!container) return;
    if (markedEngraving !== engraving) {
      // New engraving: new elements, new positions.
      markedEngraving = engraving;
      applied.clear();
      markPos.clear();
    }
    const want = new Map(entries);
    const changed = entries.filter(([id, v]) => applied.get(id) !== v && byId.has(id));
    // Reads: positions of notes never measured on this engraving.
    const unmeasured = changed.filter(([id]) => !markPos.has(id));
    if (unmeasured.length) {
      const origin = container.getBoundingClientRect();
      for (const [id] of unmeasured) {
        const el = byId.get(id)!;
        const r = (el.querySelector(".notehead") ?? el).getBoundingClientRect();
        markPos.set(id, { x: r.left + r.width / 2 - origin.left, y: r.top - origin.top - 14 });
      }
    }
    // Writes: classes of notes cleared or judged differently.
    for (const [id, v] of applied) {
      if (want.get(id) === v) continue;
      byId.get(id)?.classList.remove(MARK[v].cls);
      applied.delete(id);
    }
    for (const [id, v] of changed) {
      byId.get(id)!.classList.add(MARK[v].cls);
      applied.set(id, v);
    }
    const next: { id: string; x: number; y: number; v: Verdict }[] = [];
    for (const [id, v] of entries) {
      const p = markPos.get(id);
      if (p) next.push({ id, ...p, v });
    }
    marks = next;
  }

  function setHighlight(ids: string[]): void {
    for (const el of highlighted) el.classList.remove("is-playing");
    highlighted = [];
    for (const id of ids) {
      const el = byId.get(id) ?? byId.get(baseId(id));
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
  {#each marks as m (m.id)}
    <span
      class="mark pointer-events-none absolute -translate-x-1/2 rounded-pill px-1 text-[11px] leading-4 font-semibold {MARK[
        m.v
      ].cls}"
      style="left: {m.x}px; top: {m.y}px"
      title={MARK[m.v].label}
      aria-label={MARK[m.v].label}>{MARK[m.v].sym}</span
    >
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
  .score :global(g.pr-hit) {
    color: var(--good);
  }
  .score :global(g.pr-timing) {
    color: var(--warning);
  }
  .score :global(g.pr-wrong) {
    color: var(--critical);
  }
  .score :global(g.pr-missed) {
    color: var(--ink-muted);
  }
  .mark {
    background: var(--surface-0);
  }
  .mark.pr-hit {
    color: var(--good);
  }
  .mark.pr-timing {
    color: var(--warning);
  }
  .mark.pr-wrong {
    color: var(--critical);
  }
  .mark.pr-missed {
    color: var(--ink-muted);
  }
  .cursor {
    will-change: transform;
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--brand) 18%, transparent);
  }
</style>
