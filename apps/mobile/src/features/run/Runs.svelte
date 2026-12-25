<script lang="ts">
  import Empty from '../../lib/components/Empty.svelte';
  import PagerEnd from '../../lib/components/PagerEnd.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { fitness } from '../../lib/fitness.svelte';
  import { formatStart, t } from '../../lib/i18n';
  import { call, type RunSummary } from '../../lib/ipc';
  import { Pager } from '../../lib/pager.svelte';
  import { router } from '../../lib/router.svelte';
  import { clock, pace } from '../../lib/values';
  import { shortKilometres } from './texts';

  const pager = new Pager<RunSummary>(
    (cursor) => call('run_list', { cursor }),
    (run) => run.sessionId,
  );
  $effect(() => {
    void fitness.version;
    void pager.reload();
  });
</script>

<Screen title={t('run.history')}>
  {#if pager.items.length}
    <ul class="overflow-hidden rounded-2xl border border-line bg-surface">
      {#each pager.items as run (run.sessionId)}
        <li class="border-b border-line last:border-b-0">
          <button
            type="button"
            class="w-full px-4 py-3 text-left active:bg-accent-soft"
            onclick={() => void router.push({ name: 'activity-view', id: run.sessionId })}
          >
            <span class="block font-semibold">{run.title ?? t('activity.RUNNING')}</span>
            <span class="block text-sm text-muted">{formatStart(run.startedAtMs, run.utcOffsetMinutes)}</span>
            <span class="block">
              {shortKilometres(run.distanceM) ?? t('run.unavailable')} · {clock(
                run.activeMs,
              )}{#if run.paceSPerKm !== null}&nbsp;· {pace(run.paceSPerKm)}{/if}
            </span>
            {#if !run.counted}<span class="block text-sm text-muted">{t('origin.notCounted')}</span>{/if}
          </button>
        </li>
      {/each}
    </ul>
  {:else if pager.loaded}
    <Empty text={t('run.none')} />
  {/if}
  <PagerEnd {pager} />
</Screen>
