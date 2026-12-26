<script lang="ts">
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { fitness, Source } from '../../lib/fitness.svelte';
  import { plural, t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { formName, picture, weekText } from './forms';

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
          class="aspect-square w-full max-w-64 animate-screen rounded-3xl bg-white object-contain"
        />
        <p class="mt-2 text-xl font-bold tracking-tight">{formName(form)}</p>
        <p class="metric">{t('companion.level', { level: companion.level })}</p>
        <p class="font-medium">{weekText(companion)}</p>
        <p class="text-sm">
          {next
            ? plural('companion.next', next.level - companion.level, { name: formName(next) })
            : t('companion.end')}
        </p>
      </div>
      <p class="text-muted">{t('companion.rules')}</p>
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
                class="aspect-square w-full max-w-32 rounded-2xl bg-white object-contain {step.level >
                form.level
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
