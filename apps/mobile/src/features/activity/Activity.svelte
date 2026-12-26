<script lang="ts">
  import Bento from '../../lib/components/Bento.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Icon from '../../lib/components/Icon.svelte';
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
  import { router } from '../../lib/router.svelte';
  import { run } from '../../lib/run.svelte';
  import { clock } from '../../lib/values';
  import Bell from '../notifications/Bell.svelte';
  import CompanionCard from '../companion/CompanionCard.svelte';
  import ReadyCard from '../gym/ReadyCard.svelte';
  import { progress } from '../personal/steps';
  import PlannedRow from '../plan/PlannedRow.svelte';
  import { goalText, weekShare } from '../progress/goals';
  import ActivityRow from './ActivityRow.svelte';
  import { openSession } from './open';
  import OpenNow from './OpenNow.svelte';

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
  const ready = new Source(() => call('gym_suggest', { occurrence: null }));
  const isOpen = $derived(Boolean(open.value ?? run.open));

  /** Someone who only named other activities is not asked to go to the gym. */
  const likesGym = $derived.by(() => {
    const liked = personal.value?.profile.activities ?? [];
    return !liked.length || liked.includes('GYM');
  });

  /** Only until all steps were seen. */
  const unfinished = $derived.by(() => {
    const view = personal.value;
    return view && !view.isFinished ? (view.step ?? 'GOALS') : undefined;
  });
  /** The favorite way to train is the large one. */
  const ways = $derived.by(() => {
    const all = [
      {
        type: 'GYM',
        icon: 'STRONG',
        label: t('activity.gym'),
        onclick: () => router.push({ name: 'gym-ready' }),
      },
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
</script>

<Screen title={t('activity.title')} back={false}>
  {#snippet actions()}<Bell />{/snippet}
  <ErrorBox error={run.watching.error} retry={run.watch} busy={run.watching.busy} />
  <ErrorBox error={open.error} retry={open.reload} busy={open.busy} />
  {#if isOpen}<OpenNow run={run.open} open={open.value ?? null} />{/if}

  {#if unfinished}
    <LinkRows
      rows={[
        {
          label: t('personal.title'),
          note: progress(unfinished),
          icon: 'target',
          route: { name: 'personalize', step: unfinished },
        },
      ]}
    />
  {/if}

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
          <p class="px-1 text-muted">{t('plan.empty.today')}</p>
          {#if likesGym}
            <Loaded source={ready}>
              {#snippet children(suggestion)}<ReadyCard {suggestion} blocked={isOpen} />{/snippet}
            </Loaded>
          {/if}
          <div class="flex flex-wrap gap-2">
            <Button icon="list" onclick={() => void router.push({ name: 'programs' })}>
              {t('program.choose')}
            </Button>
            <Button kind="quiet" onclick={() => void router.push({ name: 'plan-edit', id: null })}>
              {t('plan.make')}
            </Button>
          </div>
        {/if}
      {/snippet}
    </Loaded>
  </Section>

  <Section title={t('activity.begin')}>
    {#if isOpen}
      <p>{t('activity.finishFirst')}</p>
    {:else}
      {const [favorite, ...others] = $derived(ways)}
      {#if favorite}
        <Bento>
          <Tile main icon={favorite.icon} label={favorite.label} onclick={favorite.onclick} />
        </Bento>
      {/if}
      {#if likesGym}
        <LinkRows
          rows={[
            {
              label: t('quick.title'),
              note: t('quick.note'),
              icon: 'done',
              route: { name: 'quick-log', id: null },
            },
          ]}
        />
      {/if}
      <details class="group">
        <summary class="flex min-h-12 items-center gap-1 font-medium text-accent-ink">
          {t('activity.otherWays')}
          <span class="rotate-90 group-open:-rotate-90"><Icon name="next" size={20} /></span>
        </summary>
        <div class="flex flex-col gap-3 pt-2">
          {#each others as { type, icon, label, onclick } (type)}
            <Button {icon} onclick={() => void onclick()}>
              {label}
            </Button>
          {/each}
          {#if !likesGym}
            <Button icon="STRONG" onclick={() => void router.push({ name: 'quick-log', id: null })}>
              {t('quick.title')}
            </Button>
          {/if}
          <Button icon="done" onclick={() => void router.push({ name: 'activity-edit', id: null })}>
            {t('activity.addPast')}
          </Button>
        </div>
      </details>
    {/if}
  </Section>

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

  <LinkRows
    rows={[
      { label: t('plan.title'), note: t('plan.note'), icon: 'calendar', route: { name: 'plan' } },
      {
        label: t('gym.exercises'),
        note: t('gym.exercises.note'),
        icon: 'STRONG',
        route: { name: 'exercises' },
      },
      { label: t('progress.title'), note: t('progress.note'), icon: 'chart', route: { name: 'progress' } },
    ]}
  />

  {#if recent.error || recent.value?.items.length}
    <Section title={t('activity.recent')}>
      <Loaded source={recent}>
        {#snippet children({ items })}
          <ul class="overflow-hidden card">
            {#each items.slice(0, 3) as activity (activity.id)}<ActivityRow {activity} />{/each}
          </ul>
          <Button kind="quiet" onclick={() => void router.push({ name: 'activities' })}>
            {t('activity.all')}
          </Button>
        {/snippet}
      </Loaded>
    </Section>
  {/if}
</Screen>
