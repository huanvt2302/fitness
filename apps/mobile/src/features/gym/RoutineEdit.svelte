<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { t } from '../../lib/i18n';
  import { call, CommandError, type Exercise, type Routine } from '../../lib/ipc';
  import RoutineForm from './RoutineForm.svelte';

  let { id }: { id: string | null } = $props();
  const loading = new Action();
  let found = $state.raw<{ routine?: Routine; exercises: Exercise[] }>();

  const load = () =>
    loading.read(async () => {
      if (!id) return void (found = { exercises: [] });
      const routine = (await call('routine_list')).find((item) => item.id === id);
      if (!routine) {
        throw new CommandError({
          code: 'NOT_FOUND',
          messageKey: 'error.notFound',
          retryable: false,
          fields: [],
        });
      }
      // The history also knows exercises that were removed from the list.
      const histories = await Promise.all(
        routine.exercises.map(({ exerciseId }) => call('exercise_history', { id: exerciseId })),
      );
      found = { routine, exercises: histories.map(({ exercise }) => exercise) };
    });
  onMount(() => void load());
</script>

<Screen title={id ? t('gym.routine.edit') : t('gym.routine.new')}>
  <ErrorBox error={loading.error} retry={load} busy={loading.busy} />
  {#if found}<RoutineForm {...found} />{:else if loading.busy}<Loading />{/if}
</Screen>
