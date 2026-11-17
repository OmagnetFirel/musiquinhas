<script lang="ts">
  import { api } from "../ipc";
  import { t } from "../i18n";

  interface Props {
    path: string;
    pageCount: number;
    /** Pages where the classifier saw staves (highlighted as suggestions). */
    suggested?: number[];
    selected: number | null;
    onselect: (page: number) => void;
  }
  let { path, pageCount, suggested = [], selected, onselect }: Props = $props();

  // Thumbnails load lazily as they scroll into view (a method book has ~70 pages).
  let thumbs = $state<Record<number, string>>({});
  // Bookkeeping only (not rendered), so a plain Set is intended.
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  const loading = new Set<number>();

  function lazy(node: HTMLElement, page: number) {
    const io = new IntersectionObserver(
      (entries) => {
        if (!entries.some((e) => e.isIntersecting) || thumbs[page] || loading.has(page)) return;
        loading.add(page);
        void api
          .pdfPageImage(path, page, 220)
          .then((url) => (thumbs[page] = url))
          .finally(() => loading.delete(page));
      },
      { rootMargin: "300px" },
    );
    io.observe(node);
    return { destroy: () => io.disconnect() };
  }
</script>

<div class="grid grid-cols-[repeat(auto-fill,minmax(120px,1fr))] gap-3">
  {#each Array.from({ length: pageCount }, (_, i) => i) as page (page)}
    <button
      type="button"
      use:lazy={page}
      class="group flex flex-col items-center gap-1 rounded-input p-1.5 transition-colors duration-fast ease-out
        {selected === page ? 'bg-nav-active-bg' : 'hover:bg-surface-2'}"
      aria-pressed={selected === page}
      onclick={() => onselect(page)}
    >
      <div
        class="aspect-[1/1.41] w-full overflow-hidden rounded-input border bg-surface-0
          {selected === page ? 'border-brand' : 'border-border'}"
      >
        {#if thumbs[page]}
          <img
            src={thumbs[page]}
            alt={t("pdf.pageN", { n: page + 1 })}
            class="h-full w-full object-contain"
          />
        {/if}
      </div>
      <span
        class="tabular text-xs {selected === page
          ? 'font-medium text-nav-active-fg'
          : 'text-ink-2'}"
      >
        {page + 1}{suggested.includes(page) ? " ♪" : ""}
      </span>
    </button>
  {/each}
</div>
