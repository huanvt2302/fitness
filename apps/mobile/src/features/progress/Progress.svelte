<script lang="ts">
  import BarChart, { type Bar } from '../../lib/components/BarChart.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import LinkRows from '../../lib/components/LinkRows.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import Tabs from '../../lib/components/Tabs.svelte';
  import { Source } from '../../lib/fitness.svelte';
  import { formatDay, formatNumber, plural, t } from '../../lib/i18n';
  import { call, type PeriodKind, type PeriodTotals } from '../../lib/ipc';
  import { router, type Route } from '../../lib/router.svelte';
  import { clock, exerciseName, kilometres, recordText, setText } from '../../lib/values';

  let period = $state<PeriodKind>('WEEK');
  /** With its period, because the one that is chosen changes before the answer arrives. */
  const source = new Source(async () => {
    const asked = period;
    return { ...(await call('analytics_get', { period: asked })), asked };
  });

  type Shown = { value: number | null; text: string };
  const bars = (periods: PeriodTotals[], asked: PeriodKind, show: (total: PeriodTotals) => Shown): Bar[] =>
    periods.map((total) => ({ ...show(total), ...labels(total, asked) }));

  function labels({ fromDate, toDate }: PeriodTotals, asked: PeriodKind) {
    if (asked === 'MONTH') {
      return {
        label: formatDay(fromDate, { month: 'short' }),
        longLabel: formatDay(fromDate, { month: 'long', year: 'numeric' }),
      };
    }
    const [from, to] = [fromDate, toDate].map((day) => formatDay(day, { day: 'numeric', month: 'short' }));
    return { label: formatDay(fromDate, { day: 'numeric', month: 'numeric' }), longLabel: `${from} – ${to}` };
  }

  const minutes = ({ activeMs }: PeriodTotals): Shown => {
    const value = Math.floor(activeMs / 60_000);
    return { value, text: t('plan.minutes', { count: formatNumber(value) }) };
  };
</script>

{#snippet row(title: string, text: string, route: Route)}
  <li class="border-b border-line last:border-b-0">
    <button
      type="button"
      class="flex min-h-14 w-full items-center gap-3 px-4 py-3 text-left transition-colors active:bg-accent-soft"
      onclick={() => void router.push(route)}
    >
      <span class="min-w-0 flex-1">
        <span class="block font-medium">{title}</span><span class="block text-sm text-muted">{text}</span>
      </span>
      <span class="text-muted"><Icon name="next" size={18} /></span>
    </button>
  </li>
{/snippet}

<Screen title={t('progress.title')}>
  <Tabs
    label={t('progress.show')}
    options={[
      { value: 'WEEK', label: t('progress.weeks') },
      { value: 'MONTH', label: t('progress.months') },
    ]}
    bind:value={period}
  />
  <Loaded {source}>
    {#snippet children({ asked, periods, types, weeksInARow, bestWeeksInARow, records, strength })}
      {const unknown = $derived(periods.reduce((sum, total) => sum + total.withoutDistance, 0))}
      {#if bestWeeksInARow === 0}
        <Empty text={t('progress.empty')} />
      {:else}
        <Section title={t('progress.row')}>
          <p class="flex items-center gap-3 glow p-5 text-xl font-semibold tracking-tight">
            <Icon name="FIRE" size={28} />
            {t('progress.row.value', { now: weeksInARow, best: bestWeeksInARow })}
          </p>
        </Section>
        <BarChart
          title={t('progress.workouts')}
          bars={bars(periods, asked, ({ workouts }) => ({
            value: workouts,
            text: plural('count.workouts', workouts),
          }))}
        />
        <BarChart title={t('progress.minutes')} bars={bars(periods, asked, minutes)} />
        {#if periods.some(({ distanceM }) => distanceM)}
          <BarChart
            title={t('progress.distance')}
            bars={bars(periods, asked, ({ distanceM }) => ({
              value: distanceM,
              text: kilometres(distanceM),
            }))}
          />
        {/if}
        {#if unknown}
          <p class="text-sm text-muted">{t('progress.noDistance', { count: unknown })}</p>
        {/if}
        {#if types.length}
          <Section title={t('progress.types')}>
            <dl class="grid grid-cols-[1fr_auto] gap-x-4 gap-y-2 card p-4">
              {#each types as type (type.activityType)}
                <dt>{t(`activity.${type.activityType}`)}</dt>
                <dd class="font-semibold tabular-nums">{clock(type.activeMs)}</dd>
              {/each}
            </dl>
          </Section>
        {/if}
        {#if records.length}
          <Section title={t('progress.records')}>
            <ul class="overflow-hidden card">
              {#each records as record (record.kind)}
                {@render row(
                  t(`record.${record.kind}`),
                  `${recordText(record)}, ${formatDay(record.date, { dateStyle: 'medium' })}`,
                  { name: 'activity-view', id: record.sessionId },
                )}
              {/each}
            </ul>
          </Section>
        {/if}
        {#if strength.length}
          <Section title={t('progress.strength')}>
            <ul class="overflow-hidden card">
              {#each strength as { exercise, heaviest, mostReps } (exercise.id)}
                {const best = $derived(heaviest ?? mostReps)}
                {@render row(exerciseName(exercise), best ? setText(best) : '', {
                  name: 'exercise',
                  id: exercise.id,
                })}
              {/each}
            </ul>
          </Section>
        {/if}
      {/if}
    {/snippet}
  </Loaded>
  <LinkRows
    rows={[
      { label: t('goals.title'), icon: 'target', route: { name: 'goals' } },
      { label: t('run.history'), icon: 'activity', route: { name: 'runs' } },
      { label: t('recap.title'), icon: 'calendar', route: { name: 'recap' } },
      { label: t('training.title'), icon: 'chart', route: { name: 'training' } },
    ]}
  />
</Screen>
