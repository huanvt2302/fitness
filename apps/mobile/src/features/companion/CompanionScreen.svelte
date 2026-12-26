<script lang="ts">
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { fitness, Source } from '../../lib/fitness.svelte';
  import { plural, t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { backdrop, formName, picture, streakText, weekText } from './forms';

  const source = new Source(() => call('companion_get'));

  /** Once it is on the screen, the change is no longer news. */
  let told = false;
  $effect(() => {
    const companion = source.value;
    if (!companion?.isNew || told) return;
    told = true;
    const { species, stage } = companion.form;
    void call('companion_seen', { species, stage }).then(
      () => fitness.changed(),
      // It is told again next time.
      () => undefined,
    );
  });
</script>

<Screen title={t('companion.title')}>
  <Loaded {source}>
    {#snippet children(companion)}
      {const form = $derived(companion.form)}
      {const next = $derived(companion.next)}
      <div class="flex flex-col items-center gap-2 glow p-5 text-center">
        <img
          src={picture(form)}
          alt=""
          class="aspect-square w-full max-w-64 animate-screen rounded-3xl object-contain"
          style={backdrop(companion.color)}
        />
        <p class="mt-2 text-xl font-bold tracking-tight">{formName(form)}</p>
        <p class="metric">{t('companion.level', { level: companion.level })}</p>
        <p class="font-semibold">{streakText(companion)}</p>
        <p>{weekText(companion)}</p>
        <p class="text-sm">
          {next
            ? plural('companion.next', next.level - companion.level, { name: formName(next) })
            : t('companion.end')}
        </p>
      </div>
      <p class="text-muted">{t('companion.rules')}</p>
      <Section title={t('companion.colors')}>
        <p class="text-muted">{t('companion.colors.about')}</p>
        <ol class="grid grid-cols-[repeat(auto-fit,minmax(min(3.25rem,100%),1fr))] gap-2">
          {#each companion.colors as weeks, index (weeks)}
            <li class="flex flex-col items-center gap-1 text-center text-sm">
              <span
                class="h-12 w-full rounded-2xl {index + 1 === companion.color
                  ? 'ring-2 ring-accent ring-offset-2 ring-offset-ground'
                  : ''}"
                style={backdrop(index + 1)}
              ></span>
              <span>{plural('companion.colors.from', weeks)}</span>
              {#if index + 1 === companion.color}<span class="font-semibold">{t('companion.now')}</span>{/if}
            </li>
          {/each}
        </ol>
      </Section>
      <Section title={t('companion.path')}>
        <ol class="grid grid-cols-[repeat(auto-fill,minmax(min(9rem,100%),1fr))] gap-3">
          {#each companion.path as step (step.level)}
            <li
              class="flex flex-col items-center gap-1 card p-3 text-center {step.level === form.level
                ? 'ring-2 ring-accent'
                : ''}"
            >
              <img
                src={picture(step)}
                alt=""
                class="aspect-square w-full max-w-32 rounded-2xl object-contain {step.level > form.level
                  ? 'opacity-40 grayscale'
                  : ''}"
              />
              <span class="font-semibold">{formName(step)}</span>
              <span class="text-sm text-muted">
                {step.level === form.level ? t('companion.now') : t('companion.from', { level: step.level })}
              </span>
            </li>
          {/each}
        </ol>
      </Section>
      <p class="text-sm text-muted">{t('companion.private')} {t('companion.art')}</p>
    {/snippet}
  </Loaded>
</Screen>
