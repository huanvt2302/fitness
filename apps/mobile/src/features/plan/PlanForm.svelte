<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Choices from '../../lib/components/Choices.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Select from '../../lib/components/Select.svelte';
  import Weekdays from '../../lib/components/Weekdays.svelte';
  import { today, weekday } from '../../lib/dates';
  import { fieldText } from '../../lib/errors';
  import { fitness } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call, type ActivityType, type Routine, type Schedule } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { router, type PlanStart } from '../../lib/router.svelte';
  import { readNumber, wrong } from '../../lib/values';
  import { typeOptions } from '../activity/types';
  import { askForNotifications } from './reminders';

  type Props = { schedule?: Schedule; routines: Routine[]; start: PlanStart; rest: boolean };
  let props: Props = $props();
  const { schedule: old, routines, start: given, rest } = untrack(() => ({ ...props }));

  const now = today();
  const REMINDERS = [0, 15, 30, 60, 1440] as const;
  const kept = old ? old.reminderMinutesBefore : given.remind ? 60 : null;
  const reminderOptions = [
    { value: '', label: t('plan.reminder.none') },
    ...REMINDERS.map((value) => ({ value: String(value), label: t(`plan.reminder.${value}`) })),
  ];

  const action = new Action();
  const ending = new Action();
  const repeats = Boolean(old?.weekdays.length);
  let title = $state(old?.title ?? given.title ?? '');
  let type = $state<ActivityType>(old?.activityType ?? 'GYM');
  // A routine that was removed is no longer offered.
  let routineId = $state(routines.find((routine) => routine.id === old?.routineId)?.id ?? '');
  let often = $state<'once' | 'weekly'>(repeats ? 'weekly' : 'once');
  // A repeating plan that has begun changes from today on.
  let start = $state(old ? (repeats && old.startDate < now ? now : old.startDate) : (given.date ?? now));
  let weekdays = $state(untrack(() => (old?.weekdays.length ? old.weekdays : [weekday(start)])));
  let end = $state(old?.endDate ?? '');
  let time = $state(old?.localTime ?? given.time ?? '18:00');
  let minutes = $state(old?.plannedMinutes ? String(old.plannedMinutes) : '');
  let reminder = $state(kept === null ? '' : String(kept));

  const save = () =>
    action.run(async () => {
      const screen = router.screen;
      const isWeekly = often === 'weekly';
      if (isWeekly && !weekdays.length) throw wrong('weekdays', 'required');
      if (!start) throw wrong('startDate', 'required');
      if (!time) throw wrong('localTime', 'required');
      await call('schedule_save', {
        id: old?.id ?? null,
        title: rest ? '' : title.trim(),
        activityType: rest ? 'OTHER' : type,
        routineId: type === 'GYM' && routineId ? routineId : null,
        isRestDay: rest,
        startDate: start,
        endDate: isWeekly && end ? end : null,
        localTime: time,
        weekdays: isWeekly ? [...weekdays].sort() : [],
        plannedMinutes: rest ? null : readNumber(minutes, 'plannedMinutes'),
        reminderMinutesBefore: rest || !reminder ? null : Number(reminder),
      });
      notice.show(t('app.saved'));
      fitness.changed();
      await router.close(screen);
      if (!rest && reminder) await askForNotifications();
      fitness.changed();
    });

  async function stop(scheduleId: string) {
    const screen = router.screen;
    if (!(await router.confirm(t('plan.stop.title'), [t('plan.stop.text')], t('plan.stop')))) return;
    await ending.run(async () => {
      await call('schedule_end', { id: scheduleId });
      await router.close(screen);
      fitness.changed();
    });
  }
</script>

<Form
  {action}
  shown={['title', 'startDate', 'endDate', 'localTime', 'plannedMinutes', 'weekdays']}
  onsubmit={save}
>
  {#if old && repeats}<p>{t('plan.fromToday')}</p>{/if}
  {#if !rest}
    <Field label={t('plan.name')} bind:value={title} error={fieldText(action.error, 'title')} />
    <Select label={t('plan.type')} options={typeOptions()} bind:value={type} />
    {#if type === 'GYM' && routines.length}
      <Select
        label={t('plan.routine')}
        options={[
          { value: '', label: t('gym.none') },
          ...routines.map((routine) => ({ value: routine.id, label: routine.name })),
        ]}
        bind:value={routineId}
      />
    {/if}
  {/if}
  <Choices
    label={t('plan.repeat')}
    options={[
      { value: 'once', label: t('plan.once') },
      { value: 'weekly', label: t('plan.weekly') },
    ]}
    bind:value={often}
  />
  {#if often === 'weekly'}
    <Weekdays label={t('plan.weekdays')} bind:value={weekdays} error={fieldText(action.error, 'weekdays')} />
  {/if}
  <Field
    label={t(often === 'weekly' ? 'plan.start.date' : 'plan.date')}
    type="date"
    bind:value={start}
    error={fieldText(action.error, 'startDate')}
  />
  {#if often === 'weekly'}
    <Field
      label={t('plan.end')}
      hint={t('plan.end.hint')}
      type="date"
      bind:value={end}
      error={fieldText(action.error, 'endDate')}
    />
  {/if}
  {#if !rest}
    <Field
      label={t('plan.time')}
      type="time"
      bind:value={time}
      error={fieldText(action.error, 'localTime')}
    />
    <Field
      label={t('plan.length')}
      hint={t('activity.optional')}
      bind:value={minutes}
      error={fieldText(action.error, 'plannedMinutes')}
      inputmode="numeric"
    />
    <Select label={t('plan.reminder')} options={reminderOptions} bind:value={reminder} />
  {/if}
  <Button kind="primary" type="submit" busy={action.busy}>{t('app.save')}</Button>
</Form>
{#if old}
  <ErrorBox error={ending.error} />
  <Button kind="quiet" busy={ending.busy} onclick={() => stop(old.id)}>{t('plan.stop')}</Button>
{/if}
