<script lang="ts">
  import Sidebar from "./lib/components/Sidebar.svelte";
  import PlayerBar from "./lib/components/PlayerBar.svelte";
  import Library from "./lib/screens/Library.svelte";
  import Import from "./lib/screens/Import.svelte";
  import Player from "./lib/screens/Player.svelte";
  import Settings from "./lib/screens/Settings.svelte";
  import Review from "./lib/screens/Review.svelte";
  import ChordChart from "./lib/screens/ChordChart.svelte";
  import Placeholder from "./lib/screens/Placeholder.svelte";
  import { NAV } from "./lib/nav";
  import { router } from "./lib/router.svelte";
  import { player } from "./lib/player.svelte";
  import { warmUpVerovio } from "./lib/verovio/client";
  import type { MessageKey } from "./lib/i18n";

  $effect(() => {
    void player.init();
    warmUpVerovio();
  });

  const entry = $derived(NAV.find((n) => n.id === router.current) ?? NAV[0]!);
  const wide = $derived(
    router.current === "player" ||
      router.current === "practice" ||
      router.current === "review" ||
      router.current === "chart",
  );
</script>

<div class="flex h-full flex-col">
  <div class="flex min-h-0 flex-1">
    <Sidebar current={router.current} onselect={(id) => router.go(id)} />
    <main data-scroll class="min-w-0 flex-1 overflow-y-auto px-10 py-8">
      <div class="mx-auto {wide ? 'max-w-7xl' : 'max-w-5xl'}">
        <!-- Player stays mounted so the engraving survives navigation. -->
        <div hidden={router.current !== "player" && router.current !== "practice"}><Player /></div>
        {#if router.current === "library"}
          <Library />
        {:else if router.current === "import"}
          <Import />
        {:else if router.current === "chart"}
          <ChordChart />
        {:else if router.current === "review"}
          <Review />
        {:else if router.current === "metrics"}
          <!-- Lazy: ECharts (~700 KB) only loads when the screen is opened. -->
          {#await import("./lib/screens/Metrics.svelte") then { default: Metrics }}
            <Metrics />
          {/await}
        {:else if router.current === "theory"}
          <!-- Lazy: lessons, Markdown parser and their components load on first visit. -->
          {#await import("./lib/screens/Theory.svelte") then { default: Theory }}
            <Theory />
          {/await}
        {:else if router.current === "settings"}
          <Settings />
        {:else if router.current !== "player" && router.current !== "practice"}
          <Placeholder
            title={entry.label}
            description={`screens.${router.current}` as MessageKey}
            phase={entry.phase}
          />
        {/if}
      </div>
    </main>
  </div>
  <PlayerBar />
</div>
