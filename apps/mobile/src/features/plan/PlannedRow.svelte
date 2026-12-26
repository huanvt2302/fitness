<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import { fitness } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call, type OccurrenceAction, type PlannedWorkout } from '../../lib/ipc';
  import { router, type Choice } from '../../lib/router.svelte';
  import { run } from '../../lib/run.svelte';
  import { startTimer } from '../activity/open';

  /** `blocked`: something else is open, so nothing can be started. */
  type Props = { workout: PlannedWorkout; today: string; blocked?: boolean };
  let { workout, today, blocked = false }: Props = $props();
  const action = new Action();
  const status = $derived(workout.status);
  const title = $derived(workout.title);
  const waits = $derived(status === 'PLANNED' || status === 'PAST');

  const start = () =>
    action.run(async () => {
      const { activityType, occurrence } = workout;
      if (activityType === 'RUNNING') return router.push({ name: 'run', occurrence });
      if (activityType === 'GYM') return router.push({ name: 'gym-ready', occurrence });
      await startTimer(activityType, title, occurrence);
      await router.push({ name: 'session' });
    });

  const change = (name: OccurrenceAction) =>
    action.run(async () => {
      await call('occurrence_change', {
        occurrence: workout.occurrence,
        action: name,
        newDate: null,
        newTime: null,
      });
      fitness.changed();
    });

  async function more() {
    const choices: Choice[] = [];
    if (waits) {
      choices.push({ value: 'SKIP', label: t('plan.skip') }, { value: 'move', label: t('plan.move') });
      if (workout.date <= today) choices.push({ value: 'record', label: t('plan.addRecord') });
    }
    if (status === 'SKIPPED' || status === 'DONE' || workout.isMoved)
      choices.push({ value: 'RESTORE', label: t('plan.undo') });
    choices.push({ value: 'plan', label: t('plan.change') });
    const chosen = await router.ask({ title, text: [], choices });
    if (chosen === 'SKIP' || chosen === 'RESTORE') await change(chosen);
    if (chosen === 'move') await router.push({ name: 'plan-move', workout });
    if (chosen === 'record') {
      const name = workout.activityType === 'GYM' ? 'quick-log' : 'activity-edit';
      await router.push({ name, id: null, planned: workout });
    }
    if (chosen === 'plan') await router.push({ name: 'plan-edit', id: workout.occurrence.scheduleId });
  }
</script>

<li class="flex flex-col gap-3 card p-4">
  <div>
    <p class="font-semibold">{title}</p>
    <p class="text-muted">
      {workout.localTime} · {t(`activity.${workout.activityType}`)}{#if workout.plannedMinutes}&nbsp;· {t(
          'plan.minutes',
          { count: workout.plannedMinutes },
        )}{/if}
    </p>
    <p class="text-sm">
      {t(`occurrence.${status}`)}{#if workout.isMoved}, {t('plan.moved')}{/if}
    </p>
  </div>
  <ErrorBox error={action.error} />
  <div class="flex flex-wrap gap-2">
    {#if workout.sessionId}
      {const id = $derived(workout.sessionId)}
      {#if status === 'IN_PROGRESS'}
        <Button kind="primary" onclick={() => void router.push({ name: run.open ? 'run' : 'session' })}>
          {t('plan.continue')}
        </Button>
      {:else}
        <Button onclick={() => void router.push({ name: 'activity-view', id })}>
          {t('plan.openRecord')}
        </Button>
      {/if}
    {:else}
      {#if status === 'PLANNED' && workout.date === today && !blocked}
        <Button
          kind="primary"
          busy={action.busy}
          aria-label={t('plan.start.label', { title })}
          onclick={start}
        >
          {t('plan.start')}
        </Button>
      {/if}
      {#if waits && workout.date <= today}
        <Button
          busy={action.busy}
          aria-label={t('plan.done.label', { title })}
          onclick={() => change('DONE')}
        >
          {t('plan.done')}
        </Button>
      {/if}
      <Button aria-label={t('plan.more.label', { title })} onclick={more}>{t('plan.more')}</Button>
    {/if}
  </div>
</li>
