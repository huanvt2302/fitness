<script lang="ts">
  import { onMount } from 'svelte';

  import type { Attempt } from '../lib/attempt';
  import { t } from '../lib/i18n';
  import { call, type Activity } from '../lib/ipc';
  import { primaryButton, secondaryButton } from '../lib/ui';

  let { attempt }: { attempt: Attempt } = $props();
  let activities = $state<Activity[]>();

  export async function load() {
    const page = await call('activity_list', { fromDate: '2000-01-01', toDate: '2100-01-01', cursor: null });
    activities = page.items;
  }

  /** Synthetic record for checking storage. */
  async function save(activeMs: number) {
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
    await load();
  }

  onMount(() => void attempt(load));
</script>

{#if activities}
  <section class="flex flex-col gap-3" aria-labelledby="records">
    <h2 id="records" class="text-xl font-semibold">{t('test.title')} ({activities.length})</h2>
    <button class={primaryButton} onclick={() => attempt(() => save(60_000))}>
      {t('test.add')}
    </button>
    <button class={secondaryButton} onclick={() => attempt(() => save(-1))}>
      {t('test.addInvalid')}
    </button>
    <ul class="flex flex-col gap-2">
      {#each activities as activity (activity.id)}
        <li class="rounded-xl bg-neutral-100 p-3 dark:bg-neutral-800">
          {new Date(activity.startedAtMs).toLocaleString()}
          <span class="block text-sm">
            {activity.distanceM === null ? t('test.unavailable') : `${activity.distanceM} m`}
          </span>
        </li>
      {:else}
        <li>{t('test.empty')}</li>
      {/each}
    </ul>
  </section>
{/if}
