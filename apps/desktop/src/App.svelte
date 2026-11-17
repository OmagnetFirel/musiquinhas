<script lang="ts">
  import Sidebar from "./lib/components/Sidebar.svelte";
  import PlayerBar from "./lib/components/PlayerBar.svelte";
  import Library from "./lib/screens/Library.svelte";
  import Placeholder from "./lib/screens/Placeholder.svelte";
  import { NAV, type ScreenId } from "./lib/nav";
  import { getAppInfo, type AppInfo } from "./lib/ipc";
  import type { MessageKey } from "./lib/i18n";

  let current = $state<ScreenId>("library");
  let info = $state<AppInfo | null>(null);

  $effect(() => {
    getAppInfo()
      .then((i) => (info = i))
      .catch((e: unknown) => console.error("app_info failed", e));
  });

  const entry = $derived(NAV.find((n) => n.id === current) ?? NAV[0]!);
</script>

<div class="flex h-full flex-col">
  <div class="flex min-h-0 flex-1">
    <Sidebar {current} onselect={(id) => (current = id)} />
    <main class="min-w-0 flex-1 overflow-y-auto px-10 py-8">
      <div class="mx-auto max-w-5xl">
        {#if current === "library"}
          <Library {info} onimport={() => (current = "import")} />
        {:else}
          <Placeholder
            title={entry.label}
            description={`screens.${current}` as MessageKey}
            phase={entry.phase}
          />
        {/if}
      </div>
    </main>
  </div>
  <PlayerBar />
</div>
