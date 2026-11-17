<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    pressed: boolean;
    onclick: () => void;
    title?: string;
    disabled?: boolean;
    children: Snippet;
  }
  let { pressed, onclick, title, disabled = false, children }: Props = $props();
</script>

<!-- Active state uses the brand tint (an "active state" per the visual guide). -->
<button
  type="button"
  class="inline-flex h-9 items-center gap-2 rounded-input border px-3 text-sm transition-colors duration-fast ease-out disabled:opacity-50
    {pressed
    ? 'border-transparent bg-nav-active-bg font-medium text-nav-active-fg'
    : 'border-border bg-btn-secondary-bg text-ink-2 hover:bg-surface-2'}"
  aria-pressed={pressed}
  {title}
  {disabled}
  {onclick}
>
  {@render children()}
</button>
