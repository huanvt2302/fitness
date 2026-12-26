<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import LinkRows from '../../lib/components/LinkRows.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { today } from '../../lib/dates';
  import { Source } from '../../lib/fitness.svelte';
  import { plural, t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { run } from '../../lib/run.svelte';
  import { clock } from '../../lib/values';
  import PlannedRow from '../plan/PlannedRow.svelte';
  import { goalText } from '../progress/goals';
  import ActivityRow from './ActivityRow.svelte';
  import { openSession, startGym } from './open';
  import OpenNow from './OpenNow.svelte';

  const starting = new Action();
  const open = new Source(openSession);
  const plan = new Source(async () => {
    const day = today();
    return (await call('plan_get', { fromDate: day, toDate: day })).days[0];
  });
  const week = new Source(async () => {
    const [{ periods }, { goals }] = await Promise.all([
      call('analytics_get', { period: 'WEEK' }),
      call('goal_list'),
    ]);
    return { total: periods.at(-1), goals };
  });
  const recent = new Source(() =>
    call('activity_list', { fromDate: '1970-01-01', toDate: '9999-12-31', cursor: null }),
  );
  const isOpen = $derived(Boolean(open.value ?? run.open));

  const gym = () =>
    starting.run(async () => {
      await startGym(null);
      await router.push({ name: 'session' });
    });
</script>

<Screen title={t('activity.title')} back={false}>
  <ErrorBox error={run.watching.error} retry={run.watch} busy={run.watching.busy} />
  <ErrorBox error={open.error} retry={open.reload} busy={open.busy} />
  {#if isOpen}<OpenNow run={run.open} open={open.value ?? null} />{/if}

  <Section title={t('activity.today')}>
    <Loaded source={plan}>
      {#snippet children(day)}
        {#if day.restScheduleId}<p class="font-medium">{t('plan.rest')}</p>{/if}
        {#if day.workouts.length}
          <ul class="flex flex-col gap-3">
            {#each day.workouts as workout (workout.occurrence.scheduleId + workout.occurrence.originalDate)}
              <PlannedRow {workout} today={day.date} blocked={isOpen} />
            {/each}
          </ul>
        {:else if !day.restScheduleId}
          <Empty text={t('plan.empty.today')}>
            <Button icon="calendar" onclick={() => void router.push({ name: 'plan-edit', id: null })}>
              {t('plan.make')}
            </Button>
          </Empty>
        {/if}
      {/snippet}
    </Loaded>
  </Section>

  <Section title={t('activity.begin')}>
    <ErrorBox error={starting.error} />
    {#if isOpen}
      <p>{t('activity.finishFirst')}</p>
    {:else}
      <Button kind="primary" icon="STRONG" busy={starting.busy} onclick={gym}>{t('activity.gym')}</Button>
      <Button icon="activity" onclick={() => void router.push({ name: 'run' })}>{t('run.start')}</Button>
      <Button icon="wait" onclick={() => void router.push({ name: 'timer-start' })}>
        {t('activity.timer')}
      </Button>
    {/if}
    <Button onclick={() => void router.push({ name: 'activity-edit', id: null })}>
      {t('activity.addPast')}
    </Button>
  </Section>

  <LinkRows
    rows={[{ label: t('coach.title'), note: t('coach.note'), icon: 'star', route: { name: 'coach' } }]}
  />

  <Section title={t('activity.thisWeek')}>
    <Loaded source={week}>
      {#snippet children({ total, goals })}
        <div class="rounded-2xl border border-line bg-surface p-4">
          <p class="text-xl font-bold">{plural('count.workouts', total?.workouts ?? 0)}</p>
          <p class="text-muted">{t('activity.week.time')}: {clock(total?.activeMs ?? 0)}</p>
          {#each goals as goal (goal.kind)}<p class="mt-1">{goalText(goal)}</p>{/each}
        </div>
      {/snippet}
    </Loaded>
  </Section>

  <Section title={t('activity.recent')}>
    <Loaded source={recent}>
      {#snippet children({ items })}
        {#if items.length}
          <ul class="overflow-hidden rounded-2xl border border-line bg-surface">
            {#each items.slice(0, 5) as activity (activity.id)}<ActivityRow {activity} />{/each}
          </ul>
          <Button kind="quiet" onclick={() => void router.push({ name: 'activities' })}>
            {t('activity.all')}
          </Button>
        {:else}
          <Empty text={t('activity.none')} />
        {/if}
      {/snippet}
    </Loaded>
  </Section>

  <Section title={t('activity.links')}>
    <LinkRows
      rows={[
        { label: t('plan.title'), icon: 'calendar', route: { name: 'plan' } },
        { label: t('gym.routines'), icon: 'list', route: { name: 'routines' } },
        { label: t('gym.exercises'), icon: 'STRONG', route: { name: 'exercises' } },
        { label: t('progress.title'), icon: 'chart', route: { name: 'progress' } },
        { label: t('journey.title'), icon: 'photo', route: { name: 'journey' } },
        { label: t('goals.title'), icon: 'target', route: { name: 'goals' } },
        { label: t('reminders.title'), icon: 'bell', route: { name: 'reminders' } },
        { label: t('run.history'), icon: 'activity', route: { name: 'runs' } },
        { label: t('health.title'), icon: 'HEART', route: { name: 'health' } },
      ]}
    />
  </Section>
  <p class="text-sm text-muted">{t('activity.local')}</p>
</Screen>
