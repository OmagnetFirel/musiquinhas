<script lang="ts">
  import { t, type MessageKey } from "../i18n";

  interface Props {
    title: MessageKey;
    description: MessageKey;
    phase: number;
  }
  let { title, description, phase }: Props = $props();
</script>

<header class="mb-8">
  <h1 class="text-2xl text-ink">{t(title)}</h1>
  <p class="mt-1 text-sm text-ink-2">{t(description)}</p>
</header>

<div
  class="rounded-card border border-border bg-card-bg px-6 py-10 text-center text-sm text-ink-muted shadow-card"
>
  {t("placeholder.comingIn", { phase })}
</div>
