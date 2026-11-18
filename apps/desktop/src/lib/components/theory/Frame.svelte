<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    caption?: string;
    children: Snippet;
  }
  let { caption, children }: Props = $props();
</script>

<figure class="not-prose my-6 rounded-card border border-border bg-card-bg p-4 shadow-card">
  {@render children()}
  {#if caption}<figcaption class="mt-3 text-xs text-ink-muted">{caption}</figcaption>{/if}
</figure>
