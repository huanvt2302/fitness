<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Chips from '../../lib/components/Chips.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import { addDays, localDay, localTime, moment, offsetAt, today } from '../../lib/dates';
  import { Draft } from '../../lib/draft.svelte';
  import { fieldText } from '../../lib/errors';
  import { fitness } from '../../lib/fitness.svelte';
  import { formatDay, t } from '../../lib/i18n';
  import { call, type ActivityDetail, type MuscleGroup, type PlannedWorkout } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { draftPicture, workoutPicture } from '../../lib/pictures';
  import { router } from '../../lib/router.svelte';
  import { duration, wrong } from '../../lib/values';
  import Picture from '../feed/Picture.svelte';
  import { MUSCLES } from './muscles';

  type Props = { detail?: ActivityDetail | undefined; planned?: PlannedWorkout | undefined };
  let props: Props = $props();
  const { detail, planned } = untrack(() => ({ ...props }));
  const old = detail?.activity;
  const action = new Action();
  const draft = new Draft();

  const day = old ? localDay(old.startedAtMs, old.utcOffsetMinutes) : (planned?.date ?? today());
  // Nothing is guessed. A planned start is only a proposal, as it is in the plan.
  const from = old ? localTime(old.startedAtMs, old.utcOffsetMinutes) : (planned?.localTime ?? '');
  const until = old ? localTime(old.endedAtMs, old.utcOffsetMinutes) : '';
  let date = $state(day);
  let start = $state(from);
  let end = $state(until);
  let muscles = $state<MuscleGroup[]>(detail?.quickLog?.muscles ?? []);
  let notes = $state(old?.notes ?? '');
  let kept = $state.raw(detail?.quickLog?.photo ?? null);
  const picture = $derived(
    draft.picture
      ? { ...draft.picture, src: draftPicture(draft.picture.draftId) }
      : kept && { ...kept, src: workoutPicture(kept.id) },
  );

  /** A record from another time zone keeps its zone. */
  const elsewhere =
    old && offsetAt(old.startedAtMs) !== old.utcOffsetMinutes ? old.utcOffsetMinutes : undefined;
  const isNextDay = $derived(start !== '' && end !== '' && end < start);

  /** What was not changed stays as it was, to the millisecond. */
  const times = $derived.by(() => {
    if (old && date === day && start === from && end === until)
      return { startedAtMs: old.startedAtMs, endedAtMs: old.endedAtMs, offset: old.utcOffsetMinutes };
    if (!date || !start || !end) return undefined;
    const first = moment(date, start, elsewhere);
    const last = moment(isNextDay ? addDays(date, 1) : date, end, elsewhere);
    return { startedAtMs: first.ms, endedAtMs: last.ms, offset: first.offset };
  });

  function removePhoto() {
    if (draft.picture) draft.discard();
    else kept = null;
    void router.refocus();
  }

  const save = () =>
    action.run(async () => {
      const screen = router.screen;
      if (!date || !start) throw wrong('startedAt', 'required');
      if (!times) throw wrong('endedAt', 'required');
      const { activity } = await call('quick_log_save', {
        id: old?.id ?? null,
        startedAtMs: times.startedAtMs,
        endedAtMs: times.endedAtMs,
        utcOffsetMinutes: times.offset,
        muscles: $state.snapshot(muscles),
        notes: notes.trim() || null,
        photoDraftId: draft.picture?.draftId ?? null,
        removePhoto: Boolean(detail?.quickLog?.photo) && kept === null && !draft.picture,
        occurrence: planned?.occurrence ?? null,
      });
      draft.release();
      // The record shows what was saved, and whether it is the same workout as an imported one.
      await router.close(screen, old ? undefined : { name: 'activity-view', id: activity.id });
      fitness.changed();
      notice.show(t('app.saved'));
    });
</script>

<Form {action} shown={['startedAt', 'endedAt', 'notes']} onsubmit={save}>
  <div class="flex flex-col gap-4 card p-5">
    <Field label={t('activity.date')} type="date" bind:value={date} />
    <div class="grid grid-cols-[repeat(auto-fit,minmax(min(100%,8rem),1fr))] gap-3">
      <Field
        label={t('quick.start')}
        type="time"
        bind:value={start}
        error={fieldText(action.error, 'startedAt')}
      />
      <Field label={t('quick.end')} type="time" bind:value={end} error={fieldText(action.error, 'endedAt')} />
    </div>
    <div class="glow p-4" role="status">
      <p class="text-sm">{t('quick.length')}</p>
      {#if times}
        <p class="metric">{duration(times.endedAtMs - times.startedAtMs)}</p>
      {:else}
        <p class="font-medium">{t('quick.length.missing')}</p>
      {/if}
      {#if isNextDay && date}
        <p class="mt-1 text-sm">
          {t('quick.nextDay', {
            day: formatDay(addDays(date, 1), { weekday: 'long', day: 'numeric', month: 'long' }),
          })}
        </p>
      {/if}
    </div>
  </div>
  <Chips
    label={t('quick.muscles')}
    hint={t('activity.optional')}
    options={MUSCLES.map((value) => ({ value, label: t(`muscle.${value}`) }))}
    bind:value={muscles}
  />
  <Field
    label={t('activity.notes')}
    hint={t('activity.optional')}
    bind:value={notes}
    error={fieldText(action.error, 'notes')}
    multiline
  />
  <section class="flex flex-col gap-3" aria-labelledby="quick-photo">
    <div>
      <h2 id="quick-photo" class="font-medium">{t('quick.photo')}</h2>
      <p class="text-sm text-muted">{t('activity.optional')} {t('quick.photo.private')}</p>
    </div>
    <ErrorBox error={draft.action.error} text={draft.errorText} />
    {#if picture}
      {#key picture.src}
        <div class="overflow-hidden rounded-card">
          <Picture
            src={picture.src}
            width={picture.width}
            height={picture.height}
            alt={t('quick.photo.alt')}
          />
        </div>
      {/key}
    {/if}
    <div class="flex flex-wrap gap-2">
      <Button icon="photo" busy={draft.action.busy} onclick={() => draft.choose('media_pick')}>
        {t('quick.photo.pick')}
      </Button>
      <Button icon="camera" busy={draft.action.busy} onclick={() => draft.choose('media_capture')}>
        {t('quick.photo.capture')}
      </Button>
      {#if picture}
        <Button kind="quiet" busy={action.busy} onclick={removePhoto}>{t('quick.photo.remove')}</Button>
      {/if}
    </div>
  </section>
  <!-- A photo that is still being prepared would be missing. -->
  <div
    class="sticky bottom-[calc(0.75rem+env(safe-area-inset-bottom))] flex flex-col rounded-card shadow-float"
  >
    <Button kind="primary" size="large" type="submit" busy={action.busy || draft.action.busy}>
      {t('session.save')}
    </Button>
  </div>
</Form>
