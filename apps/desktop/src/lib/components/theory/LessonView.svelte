<script lang="ts">
  import type { Component } from "svelte";
  import type { Lesson } from "../../theory/lesson";
  import { t } from "../../i18n";
  import TecladoBlock from "./TecladoBlock.svelte";
  import PautaBlock from "./PautaBlock.svelte";
  import IntervalosBlock from "./IntervalosBlock.svelte";
  import CirculoBlock from "./CirculoBlock.svelte";
  import CampoBlock from "./CampoBlock.svelte";
  import ProgressaoBlock from "./ProgressaoBlock.svelte";
  import LinhaDoTempoBlock from "./LinhaDoTempoBlock.svelte";

  let { lesson }: { lesson: Lesson } = $props();

  type BlockProps = { props: Record<string, string>; body: string };
  const BLOCKS: Record<string, Component<BlockProps>> = {
    teclado: TecladoBlock as Component<BlockProps>,
    pauta: PautaBlock,
    intervalos: IntervalosBlock as Component<BlockProps>,
    "circulo-de-quintas": CirculoBlock as Component<BlockProps>,
    "campo-harmonico": CampoBlock as Component<BlockProps>,
    progressao: ProgressaoBlock as Component<BlockProps>,
    "linha-do-tempo": LinhaDoTempoBlock,
  };
</script>

<article class="lesson">
  {#each lesson.segments as seg, i (i)}
    {#if seg.kind === "md"}
      <!-- eslint-disable-next-line svelte/no-at-html-tags -- lesson Markdown, raw HTML escaped by the parser -->
      {@html seg.html}
    {:else if BLOCKS[seg.name]}
      {@const Block = BLOCKS[seg.name]!}
      <Block props={seg.props} body={seg.body} />
    {:else}
      <p class="text-sm text-critical">✕ {t("theory.unknownBlock", { name: seg.name })}</p>
    {/if}
  {/each}
</article>

<style>
  .lesson {
    max-width: 46rem;
    font-size: 15px;
    line-height: 1.65;
    color: var(--ink-2);
  }
  .lesson :global(h2) {
    margin: 2rem 0 0.75rem;
    font-size: 24px;
    color: var(--ink);
  }
  .lesson :global(h3) {
    margin: 1.5rem 0 0.5rem;
    font-size: 20px;
    color: var(--ink);
  }
  .lesson :global(p) {
    margin: 0.75rem 0;
  }
  .lesson :global(strong) {
    color: var(--ink);
    font-weight: 600;
  }
  .lesson :global(ul),
  .lesson :global(ol:not(.not-prose ol)) {
    margin: 0.75rem 0;
    padding-left: 1.4rem;
  }
  .lesson :global(ul) {
    list-style: disc;
  }
  .lesson > :global(ol) {
    list-style: decimal;
  }
  .lesson :global(li) {
    margin: 0.25rem 0;
  }
  .lesson :global(li::marker) {
    color: var(--brand);
  }
  .lesson :global(blockquote) {
    margin: 1rem 0;
    padding: 0.5rem 1rem;
    border-left: 3px solid var(--accent-brass);
    background: var(--surface-1);
    border-radius: 0 6px 6px 0;
    color: var(--ink);
  }
  .lesson :global(code) {
    padding: 0.1rem 0.35rem;
    border-radius: 4px;
    background: var(--surface-2);
    font-size: 0.9em;
  }
  .lesson :global(table) {
    margin: 1rem 0;
    border-collapse: collapse;
    font-size: 14px;
    font-variant-numeric: tabular-nums;
  }
  .lesson :global(th),
  .lesson :global(td) {
    padding: 0.35rem 0.9rem 0.35rem 0;
    border-bottom: 1px solid var(--border);
    text-align: left;
  }
  .lesson :global(th) {
    color: var(--ink-muted);
    font-size: 12px;
    font-weight: 500;
  }
  .lesson :global(a) {
    color: var(--brand);
    text-decoration: underline;
  }
</style>
