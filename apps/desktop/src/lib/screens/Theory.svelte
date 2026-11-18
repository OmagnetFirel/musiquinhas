<script lang="ts">
  import IconArrowLeft from "@tabler/icons-svelte/icons/arrow-left";
  import IconArrowRight from "@tabler/icons-svelte/icons/arrow-right";
  import IconClock from "@tabler/icons-svelte/icons/clock";
  import Button from "../components/Button.svelte";
  import LessonView from "../components/theory/LessonView.svelte";
  import { t } from "../i18n";
  import { LESSONS, LEVEL_LABEL } from "../theory/lesson";
  import { stop } from "../theory/audio";
  import { theory } from "../theory.svelte";

  const lesson = $derived(LESSONS.find((l) => l.id === theory.lessonId) ?? null);
  const index = $derived(lesson ? LESSONS.indexOf(lesson) : -1);
  const title = (id: string) => LESSONS.find((l) => l.id === id)?.titulo ?? id;

  const tags = [...new Set(LESSONS.flatMap((l) => l.tags))].sort();
  const shown = $derived(
    theory.tag ? LESSONS.filter((l) => l.tags.includes(theory.tag!)) : LESSONS,
  );

  function open(id: string | null) {
    stop();
    theory.lessonId = id;
    document.querySelector("main")?.scrollTo({ top: 0 });
  }

  // Leaving a lesson silences its examples.
  $effect(() => () => stop());
</script>

{#if lesson}
  <nav class="mb-6 flex items-center gap-3">
    <Button variant="ghost" onclick={() => open(null)}>
      <IconArrowLeft size={16} stroke={1.75} />{t("theory.allLessons")}
    </Button>
  </nav>
  <header class="mb-6">
    <p class="mb-2 flex flex-wrap items-center gap-2 text-xs text-ink-muted">
      <span class="rounded-pill bg-nav-active-bg px-2.5 py-0.5 font-medium text-nav-active-fg"
        >{LEVEL_LABEL[lesson.nivel]}</span
      >
      <span class="inline-flex items-center gap-1"
        ><IconClock size={14} stroke={1.75} />{t("theory.minutes", { n: lesson.duracao })}</span
      >
      {#each lesson.tags as tag (tag)}<span>#{tag}</span>{/each}
    </p>
    <h1 class="text-[32px] text-ink">{lesson.titulo}</h1>
    <p class="mt-2 max-w-[46rem] text-base text-ink-2">{lesson.resumo}</p>
    {#if lesson.pre_requisitos.length}
      <p class="mt-2 text-sm text-ink-muted">
        {t("theory.after")}
        {#each lesson.pre_requisitos as p, i (p)}
          <button type="button" class="text-brand underline" onclick={() => open(p)}
            >{title(p)}</button
          >{i < lesson.pre_requisitos.length - 1 ? ", " : ""}
        {/each}
      </p>
    {/if}
  </header>

  {#key lesson.id}
    <LessonView {lesson} />
  {/key}

  <nav class="mt-10 flex flex-wrap justify-between gap-3 border-t border-border pt-5">
    {#if LESSONS[index - 1]}
      <Button onclick={() => open(LESSONS[index - 1]!.id)}>
        <IconArrowLeft size={16} stroke={1.75} />{LESSONS[index - 1]!.titulo}
      </Button>
    {:else}<span></span>{/if}
    {#if LESSONS[index + 1]}
      <Button variant="primary" onclick={() => open(LESSONS[index + 1]!.id)}>
        {LESSONS[index + 1]!.titulo}<IconArrowRight size={16} stroke={1.75} />
      </Button>
    {/if}
  </nav>
{:else}
  <header class="mb-6">
    <h1 class="text-2xl text-ink">{t("nav.theory")}</h1>
    <p class="mt-1 text-sm text-ink-2">{t("screens.theory")}</p>
  </header>

  <div class="mb-5 flex flex-wrap gap-2" role="group" aria-label={t("theory.filter")}>
    <button
      type="button"
      class="rounded-pill border px-3 py-1 text-xs {theory.tag === null
        ? 'border-brand bg-nav-active-bg text-nav-active-fg'
        : 'border-border text-ink-2 hover:bg-surface-2'}"
      aria-pressed={theory.tag === null}
      onclick={() => (theory.tag = null)}>{t("theory.allTags")}</button
    >
    {#each tags as tag (tag)}
      <button
        type="button"
        class="rounded-pill border px-3 py-1 text-xs {theory.tag === tag
          ? 'border-brand bg-nav-active-bg text-nav-active-fg'
          : 'border-border text-ink-2 hover:bg-surface-2'}"
        aria-pressed={theory.tag === tag}
        onclick={() => (theory.tag = tag)}>#{tag}</button
      >
    {/each}
  </div>

  <ol class="grid gap-4 md:grid-cols-2">
    {#each shown as l (l.id)}
      <li>
        <button
          type="button"
          class="group flex h-full w-full flex-col rounded-card border border-border bg-card-bg p-5 text-left shadow-card transition-colors duration-fast hover:border-brand"
          onclick={() => open(l.id)}
        >
          <span class="mb-2 flex items-center gap-2 text-xs text-ink-muted">
            <span class="tabular font-semibold text-brand"
              >{String(LESSONS.indexOf(l) + 1).padStart(2, "0")}</span
            >
            <span>{LEVEL_LABEL[l.nivel]}</span>·
            <span>{t("theory.minutes", { n: l.duracao })}</span>
          </span>
          <span class="font-display text-lg text-ink">{l.titulo}</span>
          <span class="mt-1 text-sm text-ink-2">{l.resumo}</span>
          {#if l.pre_requisitos.length}
            <span class="mt-3 text-xs text-ink-muted"
              >{t("theory.after")} {l.pre_requisitos.map(title).join(", ")}</span
            >
          {/if}
        </button>
      </li>
    {/each}
  </ol>
{/if}
