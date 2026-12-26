<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { t } from '../../lib/i18n';
  import { call, type ActivityDetail, type PlannedWorkout } from '../../lib/ipc';
  import QuickLogForm from './QuickLogForm.svelte';

  let { id, planned }: { id: string | null; planned?: PlannedWorkout | undefined } = $props();
  const loading = new Action();
  let detail = $state.raw<ActivityDetail>();
  const load = () =>
    loading.read(async () => {
      if (id) detail = await call('activity_get', { id });
    });
  onMount(() => void load());
</script>

<Screen title={id ? t('quick.edit') : t('quick.title')}>
  <ErrorBox error={loading.error} retry={load} busy={loading.busy} />
  {#if !id || detail}
    <QuickLogForm {detail} {planned} />
  {:else if loading.busy}
    <Loading />
  {/if}
</Screen>
