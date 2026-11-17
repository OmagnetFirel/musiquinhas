<script lang="ts">
  import { library } from "../library.svelte";

  const styles = {
    good: "bg-chip-good-bg text-chip-good-fg",
    warning: "bg-chip-warning-bg text-chip-warning-fg",
    critical: "bg-btn-danger-bg text-btn-danger-fg",
  } as const;
  const icons = { good: "✓", warning: "~", critical: "✕" } as const;

  $effect(() => {
    if (!library.message) return;
    const timer = setTimeout(() => (library.message = null), 5000);
    return () => clearTimeout(timer);
  });
</script>

{#if library.message}
  <p role="status" class="mb-4 rounded-card px-4 py-2 text-sm {styles[library.message.kind]}">
    {icons[library.message.kind]}
    {library.message.text}
  </p>
{/if}
