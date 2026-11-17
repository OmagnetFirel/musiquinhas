<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";

  type Variant = "primary" | "secondary" | "ghost" | "danger";

  interface Props extends HTMLButtonAttributes {
    variant?: Variant;
    children: Snippet;
  }

  let { variant = "secondary", children, class: cls = "", ...rest }: Props = $props();

  const styles: Record<Variant, string> = {
    primary: "bg-btn-primary-bg text-btn-primary-fg hover:bg-btn-primary-hover border-transparent",
    secondary:
      "bg-btn-secondary-bg text-btn-secondary-fg border-btn-secondary-border hover:bg-surface-2",
    ghost: "bg-transparent text-btn-ghost-fg border-transparent hover:bg-btn-ghost-hover",
    danger: "bg-btn-danger-bg text-btn-danger-fg border-transparent hover:brightness-95",
  };
</script>

<button
  type="button"
  class="inline-flex h-9 items-center gap-2 rounded-input border px-4 text-sm font-medium transition-colors duration-fast ease-out disabled:opacity-50 {styles[
    variant
  ]} {cls}"
  {...rest}
>
  {@render children()}
</button>
