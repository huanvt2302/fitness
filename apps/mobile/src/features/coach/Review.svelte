<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import LinkRows from '../../lib/components/LinkRows.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { fitness, Source } from '../../lib/fitness.svelte';
  import { currentLanguage, t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { kilograms } from '../../lib/values';
  import SentNow from './SentNow.svelte';
  import { builtInName, targetText } from './texts';

  /** `finished`: the workout has just ended, so a person who chose this gets the review without a tap. */
  let { sessionId, finished }: { sessionId: string; finished: boolean } = $props();
  const action = new Action();
  let isNew = untrack(() => finished);

  const source = new Source(async () => {
    const request = { sessionId, language: currentLanguage() };
    const [{ agreement }, review] = await Promise.all([call('coach_get'), call('coach_review_get', request)]);
    if (isNew && agreement?.afterEachWorkout && !review.review) void ask();
    isNew = false;
    return { agreement, ...review };
  });

  const ask = () =>
    action.run(async () => {
      await call('coach_review_ask', { sessionId, language: currentLanguage() });
      fitness.changed();
    });

  const use = () =>
    action.run(async () => {
      await call('coach_review_use', { sessionId });
      fitness.changed();
      notice.show(t('coach.review.used'));
    });
</script>

<Section title={t('coach.title')}>
  <Loaded {source}>
    {#snippet children({ agreement, sent, review, canUse, isUsed })}
      {#if review}
        <p class="whitespace-pre-line">{review.summary}</p>
        {#each [['coach.review.well', review.wentWell], ['coach.review.improve', review.toImprove]] as const as [title, points] (title)}
          {#if points.length}
            <h3 class="font-semibold">{t(title)}</h3>
            <ul class="flex list-disc flex-col gap-1 pl-5">
              {#each points as point, i (i)}<li>{point}</li>{/each}
            </ul>
          {/if}
        {/each}
        {#if review.changes.length}
          <h3 class="font-semibold">{t('coach.review.next')}</h3>
          <ul class="flex flex-col gap-3 rounded-2xl border border-line bg-surface p-4">
            {#each review.changes as change (change.exercise)}
              <li>
                <p class="font-medium">{builtInName(change.exercise)}</p>
                <p>
                  {targetText(change.sets, change.reps, change.restSeconds)}{change.weightG === null
                    ? ''
                    : `, ${kilograms(change.weightG)}`}
                </p>
                {#if change.reason}<p class="text-sm text-muted">{change.reason}</p>{/if}
              </li>
            {/each}
          </ul>
          {#if isUsed}
            <p role="status">{t('coach.review.used')}</p>
          {:else if canUse}
            <Button kind="primary" busy={action.busy} onclick={use}>{t('coach.review.use')}</Button>
          {/if}
        {/if}
        <p class="text-sm text-muted">{t('coach.notMedical')}</p>
      {/if}
      <ErrorBox error={action.error} />
      {#if agreement}
        <Button icon="star" busy={action.busy} onclick={ask}>
          {t(review ? 'coach.review.again' : 'coach.review.ask')}
        </Button>
        <p role="status" class="text-muted">{action.busy ? t('coach.asking') : ''}</p>
        <SentNow {sent} service={agreement.service} />
      {:else}
        <LinkRows
          rows={[{ label: t('coach.open'), note: t('coach.note'), icon: 'star', route: { name: 'coach' } }]}
        />
      {/if}
    {/snippet}
  </Loaded>
</Section>
