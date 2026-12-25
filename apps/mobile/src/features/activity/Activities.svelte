<script lang="ts">
  import Button from '../../lib/components/Button.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import PagerEnd from '../../lib/components/PagerEnd.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { fitness } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call, type Activity } from '../../lib/ipc';
  import { Pager } from '../../lib/pager.svelte';
  import { router } from '../../lib/router.svelte';
  import ActivityRow from './ActivityRow.svelte';

  const pager = new Pager<Activity>(
    (cursor) => call('activity_list', { fromDate: '1970-01-01', toDate: '9999-12-31', cursor }),
    (activity) => activity.id,
  );
  $effect(() => {
    void fitness.version;
    void pager.reload();
  });
</script>

<Screen title={t('activity.all')}>
  <Button onclick={() => void router.push({ name: 'activity-edit', id: null })}>
    {t('activity.addPast')}
  </Button>
  {#if pager.items.length}
    <ul class="overflow-hidden rounded-2xl border border-line bg-surface">
      {#each pager.items as activity (activity.id)}<ActivityRow {activity} />{/each}
    </ul>
  {:else if pager.loaded}
    <Empty text={t('activity.none')} />
  {/if}
  <PagerEnd {pager} />
</Screen>
