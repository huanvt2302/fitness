<script lang="ts">
  import BarChart from '../../lib/components/BarChart.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import LinkRows from '../../lib/components/LinkRows.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import Select from '../../lib/components/Select.svelte';
  import { Source } from '../../lib/fitness.svelte';
  import { formatDay, formatNumber, plural, t } from '../../lib/i18n';
  import { call, commandError, type Recap, type TypeTotals } from '../../lib/ipc';
  import { clock, exerciseName, kilometres, recordText } from '../../lib/values';
  import Values from './Values.svelte';
  import { lifted } from './values';

  /** `null`: the newest one with a workout. */
  let year = $state<number | null>(null);
  const source = new Source(async (): Promise<Recap> => {
    const asked = year;
    try {
      return await call('recap_get', { year: asked });
    } catch (error) {
      // The last workout of that year was deleted meanwhile.
      if (asked === null || commandError(error).code !== 'NOT_FOUND') throw error;
      return call('recap_get', { year: null });
    }
  });

  const month = (of: number, number: number, style: 'long' | 'short') =>
    formatDay(`${of}-${String(number).padStart(2, '0')}-01`, { month: style });
  const typeText = ({ activityType, workouts, activeMs, distanceM }: TypeTotals) =>
    [
      plural('count.workouts', workouts),
      clock(activeMs),
      ...(activityType === 'GYM' || activityType === 'OTHER' ? [] : [kilometres(distanceM)]),
    ].join(' · ');
</script>

<Screen title={t('recap.title')}>
  <Loaded {source}>
    {#snippet children({ years, recap })}
      {#if !recap}
        <Empty text={t('recap.empty')} />
      {:else}
        {#if years.length > 1}
          <Select
            label={t('recap.year')}
            options={years.map((option) => ({ value: String(option), label: String(option) }))}
            bind:value={() => String(recap.year), (chosen) => (year = Number(chosen))}
          />
        {/if}
        <Section title={recap.soFar ? t('recap.soFar', { year: recap.year }) : String(recap.year)}>
          <Values
            rows={[
              [t('progress.workouts'), formatNumber(recap.workouts)],
              [t('run.time'), clock(recap.activeMs)],
              [t('recap.days'), formatNumber(recap.activeDays)],
              [t('recap.weeks'), formatNumber(recap.bestWeeksInARow)],
            ]}
          />
        </Section>
        <BarChart
          title={t('recap.months')}
          bars={recap.months.map(({ month: number, workouts }) => ({
            label: month(recap.year, number, 'short'),
            longLabel: month(recap.year, number, 'long'),
            value: workouts,
            text: plural('count.workouts', workouts),
          }))}
        />
        {#if recap.busiestMonth}
          <p>{t('recap.busiest', { month: month(recap.year, recap.busiestMonth, 'long') })}</p>
        {/if}
        <Section title={t('recap.types')}>
          <Values rows={recap.types.map((type) => [t(`activity.${type.activityType}`), typeText(type)])} />
          {#if recap.withoutDistance}
            <p class="text-sm text-muted">{t('progress.noDistance', { count: recap.withoutDistance })}</p>
          {/if}
        </Section>
        {#if recap.records.length}
          <Section title={t('recap.records')}>
            <LinkRows
              rows={recap.records.map((record) => ({
                label: t(`record.${record.kind}`),
                note: `${recordText(record)}, ${formatDay(record.date, { dateStyle: 'medium' })}`,
                icon: 'star',
                route: { name: 'activity-view', id: record.sessionId },
              }))}
            />
          </Section>
        {/if}
        {#if recap.gym}
          <Section title={t('recap.gym')}>
            <Values
              rows={[
                [t('training.sets'), formatNumber(recap.gym.sets)],
                [t('training.lifted'), lifted(recap.gym.liftedG)],
              ]}
            />
            {#if recap.gym.setsWithoutWeight}
              <p class="text-sm text-muted">
                {t('training.lifted.without', { count: recap.gym.setsWithoutWeight })}
              </p>
            {/if}
            <h3 class="font-semibold">{t('recap.exercises')}</h3>
            <Values
              rows={recap.gym.exercises.map(({ exercise, sets }) => [
                exerciseName(exercise),
                plural('count.sets', sets),
              ])}
            />
          </Section>
        {/if}
        <p class="flex gap-2 text-muted"><Icon name="lock" size={20} />{t('recap.private')}</p>
      {/if}
    {/snippet}
  </Loaded>
</Screen>
