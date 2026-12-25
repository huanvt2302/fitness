<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import PagerEnd from '../../lib/components/PagerEnd.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { formatTime, t } from '../../lib/i18n';
  import { call, type Activity } from '../../lib/ipc';
  import { Pager } from '../../lib/pager.svelte';

  const action = new Action();
  const pager = new Pager<Activity>(
    (cursor) => call('activity_list', { fromDate: '2000-01-01', toDate: '2100-01-01', cursor }),
    (activity) => activity.id,
  );

  export const reload = () => pager.reload();

  /** Synthetic record for checking storage. */
  const save = (activeMs: number) =>
    action.run(async () => {
      const now = Date.now();
      await call('activity_create', {
        activityType: 'OTHER',
        title: null,
        startedAtMs: now - 60_000,
        endedAtMs: now,
        utcOffsetMinutes: -new Date().getTimezoneOffset(),
        activeMs,
        distanceM: null,
        notes: null,
      });
      await pager.reload();
    });

  onMount(() => void pager.reload());
</script>

<Section title={t('test.title')}>
  <ErrorBox error={action.error} />
  <Button kind="primary" busy={action.busy} onclick={() => save(60_000)}>{t('test.add')}</Button>
  <Button busy={action.busy} onclick={() => save(-1)}>{t('test.addInvalid')}</Button>
  {#if pager.loaded}
    <ul class="flex flex-col gap-2">
      {#each pager.items as activity (activity.id)}
        <li class="rounded-2xl border border-line bg-surface p-3">
          {formatTime(activity.startedAtMs)}
          <span class="block text-sm text-muted">
            {activity.distanceM === null ? t('test.unavailable') : `${activity.distanceM} m`}
          </span>
        </li>
      {:else}
        <li>{t('test.empty')}</li>
      {/each}
    </ul>
  {/if}
  <PagerEnd {pager} />
</Section>
