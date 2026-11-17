<script lang="ts">
  import type { Region } from "../omr.svelte";
  import { t } from "../i18n";

  interface Props {
    image: string;
    region: Region | null;
    onchange: (r: Region | null) => void;
  }
  let { image, region, onchange }: Props = $props();

  let box: HTMLDivElement | undefined = $state();
  let drag: { x0: number; y0: number } | null = null;

  function rel(e: PointerEvent): [number, number] {
    const r = box!.getBoundingClientRect();
    return [
      Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)),
      Math.min(1, Math.max(0, (e.clientY - r.top) / r.height)),
    ];
  }

  function down(e: PointerEvent): void {
    if (!box) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    const [x, y] = rel(e);
    drag = { x0: x, y0: y };
    onchange([x, y, 0, 0]);
  }

  function move(e: PointerEvent): void {
    if (!drag) return;
    const [x, y] = rel(e);
    onchange([
      Math.min(drag.x0, x),
      Math.min(drag.y0, y),
      Math.abs(x - drag.x0),
      Math.abs(y - drag.y0),
    ]);
  }

  function up(): void {
    drag = null;
    // A click without dragging clears the selection.
    if (region && (region[2] < 0.02 || region[3] < 0.02)) onchange(null);
  }
</script>

<div class="select-none">
  <p class="mb-2 text-sm text-ink-2">{t("pdf.cropHint")}</p>
  <div
    bind:this={box}
    class="relative cursor-crosshair overflow-hidden rounded-card border border-border bg-surface-0"
    role="application"
    aria-label={t("pdf.cropLabel")}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
  >
    <img src={image} alt="" class="pointer-events-none block w-full" draggable="false" />
    {#if region && region[2] > 0 && region[3] > 0}
      <!-- Dim everything outside the selection. -->
      <div
        class="pointer-events-none absolute rounded-input border-2 border-brand"
        style="left: {region[0] * 100}%; top: {region[1] * 100}%; width: {region[2] *
          100}%; height: {region[3] *
          100}%; box-shadow: 0 0 0 9999px color-mix(in srgb, var(--surface-0) 65%, transparent)"
      ></div>
    {/if}
  </div>
</div>
