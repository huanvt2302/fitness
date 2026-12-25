<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { Source } from '../../lib/fitness.svelte';
  import { formatStart, formatTime, t } from '../../lib/i18n';
  import { call, type Activity, type OverlapItem } from '../../lib/ipc';
  import { clock, kilometres } from '../../lib/values';
  import { nameOf } from '../activity/open';
  import { deviceText } from './device';

  /** `changed`: the person decided what is counted. */
  let { activity, changed }: { activity: Activity; changed: () => void } = $props();
  const source = new Source(() => call('activity_origin', { activityId: activity.id }));
  const action = new Action();

  const choose = (item: OverlapItem) =>
    action.run(async () => {
      const choice = item.merged ? 'SEPARATE' : 'MERGE';
      const request = { activityId: activity.id, otherId: item.activity.id, choice } as const;
      source.value = await call('overlap_resolve', request);
      changed();
    });
</script>

<ErrorBox error={source.error} retry={source.reload} busy={source.busy} />
{#if source.value?.imported}
  {const from = $derived(source.value.imported)}
  <Section title={t('origin.title')}>
    <p>
      {t('origin.from', { app: from.app })}{#if deviceText(from)}, {deviceText(from)}{/if}
    </p>
    <p class="text-sm text-muted">{t('origin.imported', { time: formatTime(from.importedAtMs) })}</p>
    {#if from.removedAtSource}<p>{t('origin.removed')}</p>{/if}
  </Section>
{/if}
{#if source.value?.same.length}
  <Section title={t('origin.same')}>
    <ErrorBox error={action.error} />
    <ul class="flex flex-col gap-3">
      {#each source.value.same as item (item.activity.id)}
        {const other = $derived(item.activity)}
        {const name = $derived(`${nameOf(other)}, ${other.sourceApp ?? t(`source.${other.source}`)}`)}
        <li class="flex flex-col gap-2 rounded-2xl border border-line bg-surface p-4">
          <p class="font-medium">{name}</p>
          <p class="text-sm text-muted">
            {formatStart(other.startedAtMs, other.utcOffsetMinutes)} · {clock(other.activeMs)}
          </p>
          {#if other.distanceM !== null}
            <p class="text-sm text-muted">{t('run.distance')}: {kilometres(other.distanceM)}</p>
          {/if}
          {#if other.avgHeartRateBpm !== null}
            <p class="text-sm text-muted">{t('activity.heartRate')}: {other.avgHeartRateBpm}</p>
          {/if}
          <p>{t(item.counted ? 'origin.counted' : 'origin.notCounted')}</p>
          <!-- Only two that both count can become one. -->
          {#if item.merged || activity.supersededBy === null}
            <Button
              busy={action.busy}
              aria-label={`${t(item.merged ? 'origin.separate' : 'origin.merge')}: ${name}`}
              onclick={() => choose(item)}
            >
              {t(item.merged ? 'origin.separate' : 'origin.merge')}
            </Button>
          {/if}
        </li>
      {/each}
    </ul>
  </Section>
{/if}
