<script lang="ts">
  import type { Component } from "svelte";
  import IconBooks from "@tabler/icons-svelte/icons/books";
  import IconFileImport from "@tabler/icons-svelte/icons/file-import";
  import IconChecklist from "@tabler/icons-svelte/icons/checklist";
  import IconPlayerPlay from "@tabler/icons-svelte/icons/player-play";
  import IconMicrophone from "@tabler/icons-svelte/icons/microphone";
  import IconChartBar from "@tabler/icons-svelte/icons/chart-bar";
  import IconSchool from "@tabler/icons-svelte/icons/school";
  import IconSettings from "@tabler/icons-svelte/icons/settings";
  import { t } from "../i18n";
  import { NAV, type ScreenId } from "../nav";
  import ThemeToggle from "./ThemeToggle.svelte";

  interface Props {
    current: ScreenId;
    onselect: (id: ScreenId) => void;
  }
  let { current, onselect }: Props = $props();

  // Tabler icons ship as legacy-mode components; type them loosely.
  const icons: Record<ScreenId, Component<{ size?: number; stroke?: number }>> = {
    library: IconBooks,
    import: IconFileImport,
    review: IconChecklist,
    player: IconPlayerPlay,
    practice: IconMicrophone,
    metrics: IconChartBar,
    theory: IconSchool,
    settings: IconSettings,
  } as never;
</script>

<nav
  class="flex w-56 shrink-0 flex-col border-r border-border bg-nav-bg px-3 py-4"
  aria-label="Navegação principal"
>
  <div class="mb-6 flex items-center gap-2 px-2">
    <span class="block h-2.5 w-2.5 rounded-pill bg-brass" aria-hidden="true"></span>
    <span class="font-display text-lg font-semibold text-ink">{t("app.name")}</span>
  </div>

  <ul class="flex flex-col gap-0.5">
    {#each NAV as entry (entry.id)}
      {@const Icon = icons[entry.id]}
      {@const active = entry.id === current}
      <li>
        <button
          type="button"
          class="flex h-9 w-full items-center gap-3 rounded-input px-3 text-sm transition-colors duration-fast ease-out
            {active
            ? 'bg-nav-active-bg font-medium text-nav-active-fg'
            : 'text-nav-item hover:bg-nav-hover'}"
          aria-current={active ? "page" : undefined}
          onclick={() => onselect(entry.id)}
        >
          <Icon size={16} stroke={1.75} />
          {t(entry.label)}
        </button>
      </li>
    {/each}
  </ul>

  <div class="mt-auto">
    <ThemeToggle />
  </div>
</nav>
