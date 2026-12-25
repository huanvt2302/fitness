<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Select from '../../lib/components/Select.svelte';
  import { localDay, localTime, moment, offsetAt } from '../../lib/dates';
  import { fieldText } from '../../lib/errors';
  import { fitness } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call, type ActivityDetail, type ActivityType, type PlannedWorkout } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { router } from '../../lib/router.svelte';
  import { readThousands, wrong, writeThousands } from '../../lib/values';
  import Length, { lengthText, readLength, type LengthText } from './Length.svelte';
  import { typeOptions } from './types';

  type Props = { detail?: ActivityDetail | undefined; planned?: PlannedWorkout | undefined };
  let props: Props = $props();
  const { detail, planned } = untrack(() => ({ ...props }));
  const old = detail?.activity;
  const scope = detail?.edit ?? 'ALL';
  const HOUR_MS = 3_600_000;

  const action = new Action();
  const began = old ?? { startedAtMs: Date.now() - HOUR_MS, utcOffsetMinutes: offsetAt(Date.now()) };
  const day = planned?.date ?? localDay(began.startedAtMs, began.utcOffsetMinutes);
  const time = planned?.localTime ?? localTime(began.startedAtMs, began.utcOffsetMinutes);
  const plannedMs = planned?.plannedMinutes ? planned.plannedMinutes * 60_000 : undefined;
  const lasted: LengthText =
    (old?.activeMs ?? plannedMs) === undefined
      ? { hours: '', minutes: '' }
      : lengthText(old?.activeMs ?? plannedMs ?? 0);

  let type = $state<ActivityType>(old?.activityType ?? planned?.activityType ?? 'RUNNING');
  let title = $state(old?.title ?? planned?.title ?? '');
  let notes = $state(old?.notes ?? '');
  let distance = $state(writeThousands(old?.distanceM ?? null));
  let date = $state(day);
  let clock = $state(time);
  let length = $state({ ...lasted });

  /** Values that the person did not touch are sent as they were, to the millisecond. */
  function start() {
    if (old && date === day && clock === time) return { ms: old.startedAtMs, offset: old.utcOffsetMinutes };
    if (!date) throw wrong('startedAt', 'required');
    // A record from another time zone keeps its zone.
    const elsewhere = old && offsetAt(old.startedAtMs) !== old.utcOffsetMinutes;
    const chosen = moment(date, clock, elsewhere ? old.utcOffsetMinutes : undefined);
    if (Number.isNaN(chosen.ms)) throw wrong('startedAt', 'invalid');
    return chosen;
  }

  const activeMs = () =>
    old && length.hours === lasted.hours && length.minutes === lasted.minutes
      ? old.activeMs
      : readLength(length);

  const distanceM = () =>
    old && distance === writeThousands(old.distanceM) ? old.distanceM : readThousands(distance, 'distanceM');

  const save = () =>
    action.run(async () => {
      const screen = router.screen;
      const { ms, offset } = start();
      const values = {
        activityType: type,
        // Of an import only the notes can change, so its title goes back exactly.
        title: scope === 'NOTES' ? (old?.title ?? null) : title.trim() || null,
        startedAtMs: ms,
        utcOffsetMinutes: offset,
        activeMs: activeMs(),
        distanceM: distanceM(),
        notes: notes.trim() || null,
      };
      if (old) await call('activity_update', { id: old.id, ...values });
      else {
        const occurrence = planned?.occurrence ?? null;
        await call('activity_create', { ...values, endedAtMs: ms + values.activeMs, occurrence });
      }
      await router.close(screen);
      fitness.changed();
      notice.show(t('app.saved'));
    });
</script>

<Form {action} shown={['title', 'notes', 'distanceM', 'activeMs', 'startedAt']} onsubmit={save}>
  {#if scope === 'ALL'}
    <Select label={t('activity.type')} options={typeOptions()} bind:value={type} />
  {/if}
  {#if scope !== 'NOTES'}
    <Field
      label={t('activity.name')}
      hint={t('activity.optional')}
      bind:value={title}
      error={fieldText(action.error, 'title')}
    />
  {/if}
  {#if scope === 'ALL' || scope === 'GYM'}
    <Field
      label={t('activity.date')}
      type="date"
      bind:value={date}
      error={fieldText(action.error, 'startedAt')}
    />
    <Field label={t('activity.time')} type="time" bind:value={clock} />
    <Length bind:value={length} error={fieldText(action.error, 'activeMs')} />
  {/if}
  {#if scope === 'ALL'}
    <Field
      label={t('activity.distance')}
      hint={t('activity.optional')}
      bind:value={distance}
      error={fieldText(action.error, 'distanceM')}
      inputmode="decimal"
    />
  {/if}
  <Field
    label={t('activity.notes')}
    hint={t('activity.notes.hint')}
    bind:value={notes}
    error={fieldText(action.error, 'notes')}
    multiline
  />
  <Button kind="primary" type="submit" busy={action.busy}>{t('app.save')}</Button>
</Form>
