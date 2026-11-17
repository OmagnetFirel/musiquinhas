<script lang="ts">
  import IconSun from "@tabler/icons-svelte/icons/sun";
  import IconMoon from "@tabler/icons-svelte/icons/moon";
  import IconDeviceDesktop from "@tabler/icons-svelte/icons/device-desktop";
  import { t } from "../i18n";
  import {
    applyTheme,
    loadPreference,
    nextPreference,
    savePreference,
    type ThemePreference,
  } from "../theme";

  let pref = $state<ThemePreference>(loadPreference());

  $effect(() => {
    savePreference(pref);
    return applyTheme(pref);
  });

  const label = $derived(t(`theme.${pref}`));
</script>

<button
  type="button"
  class="flex h-9 w-full items-center gap-3 rounded-input px-3 text-sm text-btn-ghost-fg transition-colors duration-fast ease-out hover:bg-btn-ghost-hover"
  title="{t('theme.label')}: {label}"
  onclick={() => (pref = nextPreference(pref))}
>
  {#if pref === "light"}
    <IconSun size={16} stroke={1.75} />
  {:else if pref === "dark"}
    <IconMoon size={16} stroke={1.75} />
  {:else}
    <IconDeviceDesktop size={16} stroke={1.75} />
  {/if}
  {label}
</button>
