<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Bento from '../../lib/components/Bento.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Icon, { type IconName } from '../../lib/components/Icon.svelte';
  import LinkRows from '../../lib/components/LinkRows.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Ring from '../../lib/components/Ring.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import Tile from '../../lib/components/Tile.svelte';
  import { today } from '../../lib/dates';
  import { Source } from '../../lib/fitness.svelte';
  import { plural, t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { router, type Route } from '../../lib/router.svelte';
  import { run } from '../../lib/run.svelte';
  import { clock } from '../../lib/values';
  import Bell from '../notifications/Bell.svelte';
  import CompanionCard from '../companion/CompanionCard.svelte';
  import { progress } from '../personal/steps';
  import PlannedRow from '../plan/PlannedRow.svelte';
  import { goalText, weekShare } from '../progress/goals';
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
  const personal = new Source(() => call('personal_get'));
  const companion = new Source(() => call('companion_get'));
  const isOpen = $derived(Boolean(open.value ?? run.open));

  const gym = () =>
    starting.run(async () => {
      await startGym(null);
      await router.push({ name: 'session' });
    });

  const forYou = $derived.by(() => {
    const view = personal.value;
    const programs = {
      label: t('program.title'),
      note: t('program.note'),
      icon: 'list' as const,
      route: { name: 'programs' as const },
    };
    if (!view || view.isFinished) return [programs];
    const step = view.step ?? 'GOALS';
    const steps = { label: t('personal.title'), note: progress(step), icon: 'target' as const };
    return [{ ...steps, route: { name: 'personalize' as const, step } }, programs];
  });
  /** The favorite way to train is the large one. */
  const ways = $derived.by(() => {
    const all = [
      { type: 'GYM', icon: 'STRONG', label: t('activity.gym'), onclick: gym },
      {
        type: 'RUNNING',
        icon: 'activity',
        label: t('run.start'),
        onclick: () => router.push({ name: 'run' }),
      },
      {
        type: 'OTHER',
        icon: 'wait',
        label: t('activity.timer'),
        onclick: () => router.push({ name: 'timer-start' }),
      },
    ] as const;
    const liked = personal.value?.profile.activities[0] ?? 'GYM';
    const first = all.find(({ type }) => type === liked) ?? all[2];
    return [first, ...all.filter((way) => way !== first)];
  });

  const links: { label: string; icon: IconName; route: Route }[] = $derived([
    { label: t('plan.title'), icon: 'calendar', route: { name: 'plan' } },
    { label: t('gym.routines'), icon: 'list', route: { name: 'routines' } },
    { label: t('gym.exercises'), icon: 'STRONG', route: { name: 'exercises' } },
    { label: t('progress.title'), icon: 'chart', route: { name: 'progress' } },
    { label: t('journey.title'), icon: 'photo', route: { name: 'journey' } },
    { label: t('goals.title'), icon: 'target', route: { name: 'goals' } },
    { label: t('reminders.title'), icon: 'bell', route: { name: 'reminders' } },
    { label: t('run.history'), icon: 'activity', route: { name: 'runs' } },
    { label: t('health.title'), icon: 'HEART', route: { name: 'health' } },
  ]);
</script>

<Screen title={t('activity.title')} back={false}>
  {#snippet actions()}<Bell />{/snippet}
  <ErrorBox error={run.watching.error} retry={run.watch} busy={run.watching.busy} />
  <ErrorBox error={open.error} retry={open.reload} busy={open.busy} />
  {#if isOpen}<OpenNow run={run.open} open={open.value ?? null} />{/if}

  <Section title={t('activity.thisWeek')}>
    <Loaded source={week}>
      {#snippet children({ total, goals })}
        {const share = $derived(weekShare(goals))}
        <!-- The numbers wrap below the ring when the text is very large. -->
        <div class="flex flex-wrap-reverse items-center justify-between gap-4 p-5 {isOpen ? 'card' : 'glow'}">
          <div class="min-w-0 flex-1 basis-40">
            <p class="metric">{plural('count.workouts', total?.workouts ?? 0)}</p>
            <p class="mt-1 text-muted">{t('activity.week.time')}: {clock(total?.activeMs ?? 0)}</p>
            {#each goals as goal (goal.kind)}<p class="mt-1 font-medium">{goalText(goal)}</p>{/each}
          </div>
          {#if share !== undefined}<Ring {share}><Icon name="target" size={28} /></Ring>{/if}
        </div>
      {/snippet}
    </Loaded>
  </Section>

  <Loaded source={companion}>
    {#snippet children(companion)}<CompanionCard {companion} />{/snippet}
  </Loaded>
  <LinkRows rows={forYou} />

  <Section title={t('activity.today')}>
    <Loaded source={plan}>
      {#snippet children(day)}
        {#if day.restScheduleId}<p class="card p-4 font-medium">{t('plan.rest')}</p>{/if}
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
      <Bento>
        {#each ways as { type, icon, label, onclick }, i (type)}
          <Tile main={i === 0} {icon} {label} busy={type === 'GYM' && starting.busy} {onclick} />
        {/each}
      </Bento>
    {/if}
    <Button onclick={() => void router.push({ name: 'activity-edit', id: null })}>
      {t('activity.addPast')}
    </Button>
  </Section>

  <Section title={t('activity.recent')}>
    <Loaded source={recent}>
      {#snippet children({ items })}
        {#if items.length}
          <ul class="overflow-hidden card">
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
    <Bento>
      {#each links as { label, icon, route } (label)}
        <Tile {label} {icon} onclick={() => router.push(route)} />
      {/each}
    </Bento>
  </Section>
  <p class="text-sm text-muted">{t('activity.local')}</p>
</Screen>
