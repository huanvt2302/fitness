<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { Source } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call, type Exercise, type Routine } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { exerciseName } from '../../lib/values';
  import { startGym } from '../activity/open';

  const source = new Source(async () => {
    const [routines, exercises] = await Promise.all([call('routine_list'), call('exercise_list')]);
    return { routines, exercises };
  });
  const action = new Action();

  /** An exercise that was removed from the list has no name here. */
  const names = (routine: Routine, exercises: Exercise[]) =>
    routine.exercises
      .map(({ exerciseId }) => exercises.find(({ id }) => id === exerciseId))
      .filter((exercise) => exercise !== undefined)
      .map(exerciseName)
      .join(', ');

  const start = (routine: Routine) =>
    action.run(async () => {
      await startGym({
        routineId: routine.id,
        // Without exercises there is nothing to lead through.
        sessionType: routine.exercises.length ? 'GUIDED_WORKOUT' : null,
      });
      await router.push({ name: 'session' });
    });
</script>

<Screen title={t('gym.routines')}>
  <Button icon="list" onclick={() => void router.push({ name: 'routine-edit', id: null })}>
    {t('gym.routine.new')}
  </Button>
  <Button icon="star" onclick={() => void router.push({ name: 'programs' })}>{t('program.title')}</Button>
  <ErrorBox error={action.error} />
  <Loaded {source}>
    {#snippet children({ routines, exercises })}
      <ul class="flex flex-col gap-3">
        {#each routines as routine (routine.id)}
          <li class="flex flex-col gap-3 card p-4">
            <h2 class="text-lg font-semibold tracking-tight">{routine.name}</h2>
            <p class="text-muted">{names(routine, exercises)}</p>
            <Button kind="primary" busy={action.busy} onclick={() => start(routine)}>
              {t('gym.routine.start', { name: routine.name })}
            </Button>
            <Button onclick={() => void router.push({ name: 'routine-edit', id: routine.id })}>
              {t('gym.routine.change', { name: routine.name })}
            </Button>
          </li>
        {/each}
      </ul>
      {#if !routines.length}<Empty text={t('gym.routines.empty')} />{/if}
    {/snippet}
  </Loaded>
</Screen>
