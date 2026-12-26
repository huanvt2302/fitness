<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Metric from '../../lib/components/Metric.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { fitness, Source } from '../../lib/fitness.svelte';
  import { formatStart, t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { workoutPicture } from '../../lib/pictures';
  import { router } from '../../lib/router.svelte';
  import { clock, duration, kilometres, pace } from '../../lib/values';
  import Review from '../coach/Review.svelte';
  import GuidedSummary from '../gym/GuidedSummary.svelte';
  import GymSets from '../gym/GymSets.svelte';
  import Picture from '../feed/Picture.svelte';
  import ActivityOrigin from '../health/ActivityOrigin.svelte';
  import RunDetail from '../run/RunDetail.svelte';
  import { nameOf } from './open';

  let { id, finished = false }: { id: string; finished?: boolean | undefined } = $props();
  const source = new Source(() => call('activity_get', { id }));
  const action = new Action();
  let editingSets = $state(false);

  async function remove() {
    const place = router.screen;
    const label = t('activity.delete');
    const text = [t('activity.delete.text')];
    if (source.value?.activity.source === 'HEALTH_CONNECT') text.push(t('origin.delete.text'));
    if (!(await router.confirm(t('activity.delete.title'), text, label))) return;
    await action.run(async () => {
      await call('activity_delete', { id });
      await router.close(place);
      fitness.changed();
    });
  }
</script>

<Screen title={source.value ? nameOf(source.value.activity) : t('session.title')}>
  <ErrorBox error={action.error} />
  <Loaded {source}>
    {#snippet children(detail)}
      {const activity = $derived(detail.activity)}
      {#if activity.supersededBy}<p role="status">{t('activity.hidden')}</p>{/if}
      {const guided = $derived(activity.sessionType === 'GUIDED_WORKOUT' && !editingSets)}
      {#if guided && detail.gym}
        <GuidedSummary gym={detail.gym} activeMs={activity.activeMs} fresh={finished} />
      {:else}
        <dl
          class="grid grid-cols-[repeat(auto-fit,minmax(min(100%,8rem),1fr))] gap-3 [&>:last-child:nth-child(odd)]:col-span-full"
        >
          <Metric label={t('activity.length')}>
            {(activity.sessionType ? duration : clock)(activity.activeMs)}
          </Metric>
          {#if activity.activityType !== 'GYM'}
            <Metric label={t('run.distance')}>{kilometres(activity.distanceM)}</Metric>
          {/if}
          {#if detail.paceSPerKm !== null}
            <Metric label={t('activity.pace')}>{pace(detail.paceSPerKm)}</Metric>
          {/if}
          {#if activity.avgHeartRateBpm !== null}
            <Metric label={t('activity.heartRate')}>{activity.avgHeartRateBpm}</Metric>
          {/if}
        </dl>
      {/if}
      <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 card p-4">
        <dt class="text-muted">{t('activity.type')}</dt>
        <dd>{t(`activity.${activity.activityType}`)}</dd>
        <dt class="text-muted">{t('activity.began')}</dt>
        <dd>{formatStart(activity.startedAtMs, activity.utcOffsetMinutes)}</dd>
        <dt class="text-muted">{t('activity.source')}</dt>
        <dd>{t(`source.${activity.source}`)}</dd>
        {#if detail.quickLog?.muscles.length}
          <dt class="text-muted">{t('quick.muscles')}</dt>
          <dd>{detail.quickLog.muscles.map((group) => t(`muscle.${group}`)).join(', ')}</dd>
        {/if}
        {#if activity.notes}
          <dt class="text-muted">{t('activity.notes')}</dt>
          <dd class="whitespace-pre-line">{activity.notes}</dd>
        {/if}
      </dl>
      {#if detail.quickLog?.photo}
        {const { id: photo, width, height } = $derived(detail.quickLog.photo)}
        <div class="overflow-hidden rounded-card">
          <Picture src={workoutPicture(photo)} {width} {height} alt={t('quick.photo.alt')} />
        </div>
      {/if}
      {#if detail.gym}
        {#if !guided}
          <GymSets
            gym={detail.gym}
            editing={editingSets}
            changed={(gym) => {
              source.value = { ...detail, gym };
            }}
          />
        {/if}
        <Button onclick={() => (editingSets = !editingSets)}>
          {t(editingSets ? 'gym.set.edit.end' : guided ? 'guided.numbers' : 'gym.set.edit')}
        </Button>
      {/if}
      {#if detail.gym?.exercises.some(({ sets }) => sets.some(({ reps }) => reps !== null))}<Review
          sessionId={id}
          {finished}
        />{/if}
      {#if activity.source === 'GPS'}<RunDetail {id} />{/if}
      <ActivityOrigin {activity} changed={fitness.changed} />
      <Button onclick={() => void router.push({ name: detail.quickLog ? 'quick-log' : 'activity-edit', id })}>
        {t('activity.edit')}
      </Button>
      {#if detail.canDelete}
        <Button kind="quiet" busy={action.busy} onclick={remove}>{t('activity.delete')}</Button>
      {/if}
    {/snippet}
  </Loaded>
</Screen>
