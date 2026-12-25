<script lang="ts">
  import BarChart from '../../lib/components/BarChart.svelte';
  import LinkRows from '../../lib/components/LinkRows.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { Source } from '../../lib/fitness.svelte';
  import { formatDay, formatNumber, plural, t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { clock, kilometres, pace } from '../../lib/values';
  import Values from './Values.svelte';
  import { lifted } from './values';

  const source = new Source(() => call('training_get'));
  const week = (start: string) =>
    t('training.week', { date: formatDay(start, { day: 'numeric', month: 'short' }) });
</script>

<Screen title={t('training.title')}>
  <Loaded {source}>
    {#snippet children({ muscles, gymWeeks, runWeeks, bestRuns })}
      {const without = $derived(gymWeeks.reduce((sum, { setsWithoutWeight }) => sum + setsWithoutWeight, 0))}
      <Section title={t('training.muscles')}>
        {#if muscles.length}
          <Values
            rows={muscles.map(({ muscleGroup, sets }) => [t(`muscle.${muscleGroup}`), formatNumber(sets)])}
          />
        {:else}
          <p class="text-muted">{t('training.muscles.none')}</p>
        {/if}
      </Section>
      {#if gymWeeks.length}
        <BarChart
          title={t('training.lifted')}
          bars={gymWeeks.map(({ weekStart, liftedG }) => ({
            label: formatDay(weekStart, { day: 'numeric', month: 'numeric' }),
            longLabel: week(weekStart),
            value: liftedG,
            text: lifted(liftedG),
          }))}
        />
        <p class="text-sm text-muted">
          {t('training.lifted.note')}
          {#if without}{t('training.lifted.without', { count: without })}{/if}
        </p>
      {:else}
        <Section title={t('training.lifted')}>
          <p class="text-muted">{t('training.lifted.none')}</p>
        </Section>
      {/if}
      <Section title={t('training.pace')}>
        {#if runWeeks.length}
          <Values
            rows={runWeeks.map(({ weekStart, runs, distanceM, paceSPerKm }) => [
              week(weekStart),
              [plural('training.runs', runs), kilometres(distanceM), pace(paceSPerKm)].join(' · '),
            ])}
          />
          <p class="text-sm text-muted">{t('training.pace.note')}</p>
        {:else}
          <p class="text-muted">{t('training.pace.none')}</p>
        {/if}
      </Section>
      <Section title={t('training.best')}>
        {#if bestRuns.length}
          <LinkRows
            rows={bestRuns.map(({ kilometres: distance, activeMs, date, sessionId }) => ({
              label: `${distance} km: ${clock(activeMs)}`,
              note: formatDay(date, { dateStyle: 'medium' }),
              icon: 'star',
              route: { name: 'activity-view', id: sessionId },
            }))}
          />
          <p class="text-sm text-muted">{t('training.best.note')}</p>
        {:else}
          <p class="text-muted">{t('training.best.none')}</p>
        {/if}
      </Section>
      <p class="text-muted">{t('training.notMedical')}</p>
    {/snippet}
  </Loaded>
</Screen>
