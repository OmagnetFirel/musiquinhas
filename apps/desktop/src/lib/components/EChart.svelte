<script lang="ts">
  import type { EChartsOption } from "echarts";
  import { echarts } from "../metrics/echarts";
  import { readPalette, type Palette } from "../metrics/charts";

  interface Props {
    /** Builds the option from the current theme's palette; rebuilt when the theme changes. */
    build: (p: Palette) => EChartsOption;
    height: number;
    label: string;
  }
  let { build, height, label }: Props = $props();

  let el: HTMLDivElement;
  let theme = $state(0);

  // Theme switches flip `data-theme` on <html>; follow them.
  $effect(() => {
    const mo = new MutationObserver(() => theme++);
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
    return () => mo.disconnect();
  });

  $effect(() => {
    const chart = echarts.init(el, null, { renderer: "svg" });
    const ro = new ResizeObserver(() => chart.resize());
    ro.observe(el);
    $effect(() => {
      void theme;
      chart.setOption(build(readPalette()), { notMerge: true });
    });
    return () => {
      ro.disconnect();
      chart.dispose();
    };
  });
</script>

<div bind:this={el} role="img" aria-label={label} style="height: {height}px" class="w-full"></div>
