<script lang="ts">
  import IconUpload from "@tabler/icons-svelte/icons/upload";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import Button from "../components/Button.svelte";
  import Notice from "../components/Notice.svelte";
  import { t } from "../i18n";
  import { hasBackend } from "../ipc";
  import { IMPORT_EXTENSIONS, library } from "../library.svelte";
  import { player } from "../player.svelte";
  import { router } from "../router.svelte";

  let dragging = $state(false);

  async function openImported(id: string | null): Promise<void> {
    if (!id) return;
    router.go("player");
    await player.open(id);
  }

  // Native drag & drop gives real file paths (the webview's HTML5 drop does not).
  $effect(() => {
    if (!hasBackend()) return;
    const unlisten = getCurrentWebview().onDragDropEvent((e) => {
      const p = e.payload;
      if (p.type === "enter" || p.type === "over") dragging = true;
      else if (p.type === "leave") dragging = false;
      else if (p.type === "drop") {
        dragging = false;
        const paths = p.paths.filter((x) =>
          IMPORT_EXTENSIONS.includes(x.split(".").pop()?.toLowerCase() ?? ""),
        );
        if (paths.length) void library.importPaths(paths).then(openImported);
        else library.message = { kind: "warning", text: t("import.unsupported") };
      }
    });
    return () => void unlisten.then((f) => f());
  });
</script>

<header class="mb-8">
  <h1 class="text-2xl text-ink">{t("nav.import")}</h1>
  <p class="mt-1 text-sm text-ink-2">{t("screens.import")}</p>
</header>

<Notice />

<section
  class="grid place-items-center rounded-card border-2 border-dashed px-6 py-16 text-center transition-colors duration-fast ease-out
    {dragging ? 'border-brand bg-nav-active-bg' : 'border-border bg-card-bg'}"
>
  <div class="mb-4 grid h-12 w-12 place-items-center rounded-pill bg-surface-2 text-brass">
    <IconUpload size={24} stroke={1.5} />
  </div>
  <h2 class="text-lg text-ink">{t("import.dropTitle")}</h2>
  <p class="mt-2 max-w-md text-sm text-ink-2">{t("import.dropHint")}</p>
  <Button variant="primary" class="mt-6" onclick={() => library.pickAndImport().then(openImported)}>
    {t("import.choose")}
  </Button>
  <p class="mt-6 text-xs text-ink-muted">{t("import.pdfSoon")}</p>
</section>
