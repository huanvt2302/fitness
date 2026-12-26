<script lang="ts">
  import Icon from '../../lib/components/Icon.svelte';
  import IconTile from '../../lib/components/IconTile.svelte';
  import { formatStart, t } from '../../lib/i18n';
  import type { Activity } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { clock, kilometres } from '../../lib/values';
  import { nameOf } from './open';
  import { activityIcon } from './types';

  let { activity }: { activity: Activity } = $props();
</script>

<li class="border-b border-line last:border-b-0">
  <button
    type="button"
    class="flex min-h-14 w-full items-center gap-3 px-4 py-3 text-left transition-colors active:bg-accent-soft"
    onclick={() => void router.push({ name: 'activity-view', id: activity.id })}
  >
    <IconTile name={activityIcon(activity.activityType)} />
    <span class="min-w-0 flex-1">
      <span class="block font-medium">{nameOf(activity)}</span>
      <span class="block text-sm text-muted">
        {formatStart(activity.startedAtMs, activity.utcOffsetMinutes)}
      </span>
      <span class="block text-sm text-muted">
        {t(`activity.${activity.activityType}`)} · {clock(
          activity.activeMs,
        )}{#if activity.distanceM !== null}&nbsp;· {kilometres(activity.distanceM)}{/if}
      </span>
      {#if activity.sourceApp}<span class="block text-sm text-muted">{activity.sourceApp}</span>{/if}
      {#if activity.supersededBy}
        <span class="block text-sm text-muted">{t('origin.notCounted')}</span>
      {/if}
    </span>
    <span class="text-muted"><Icon name="next" size={18} /></span>
  </button>
</li>
