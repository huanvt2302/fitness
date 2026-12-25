<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { t } from '../../lib/i18n';
  import { call, type Routine, type Schedule } from '../../lib/ipc';
  import type { PlanStart } from '../../lib/router.svelte';
  import PlanForm from './PlanForm.svelte';

  type Props = { id: string | null; start?: PlanStart; rest?: boolean | undefined };
  let { id, start = {}, rest = false }: Props = $props();
  const loading = new Action();
  let found = $state.raw<{ schedule?: Schedule; routines: Routine[] }>();

  const load = () =>
    loading.read(async () => {
      const [routines, schedule] = await Promise.all([
        call('routine_list'),
        id ? call('schedule_get', { id }) : undefined,
      ]);
      found = { routines, ...(schedule ? { schedule } : {}) };
    });
  onMount(() => void load());
  const isRest = $derived(found?.schedule?.isRestDay ?? rest);
</script>

<Screen title={t(id ? (isRest ? 'plan.rest.change' : 'plan.edit') : isRest ? 'plan.newRest' : 'plan.new')}>
  <ErrorBox error={loading.error} retry={load} busy={loading.busy} />
  {#if found}<PlanForm {...found} {start} rest={isRest} />{:else if loading.busy}<Loading />{/if}
</Screen>
