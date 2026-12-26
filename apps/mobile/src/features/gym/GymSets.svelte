<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import { t } from '../../lib/i18n';
  import { call, type Exercise, type GymWorkout, type RoutineExercise } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import GymExercise from './GymExercise.svelte';
  import { toRoutine, USUAL } from './targets';

  type Props = { gym: GymWorkout; editing: boolean; changed: (gym: GymWorkout) => void };
  let { gym, editing, changed }: Props = $props();
  const action = new Action();

  const add = (exercises: RoutineExercise[]) =>
    action.run(async () => changed(await call('gym_exercise_add', { sessionId: gym.sessionId, exercises })));

  /** Targets only help before the sets are done. */
  const addOne = ({ id }: Exercise) =>
    add([
      { exerciseId: id, ...(gym.isOpen ? USUAL : { targetSets: null, targetReps: null, restSeconds: null }) },
    ]);

  const fill = () =>
    action.run(async () => {
      const { workouts } = await call('gym_suggest', { occurrence: null });
      const exercises = (workouts[0]?.exercises ?? []).map(toRoutine);
      changed(await call('gym_exercise_add', { sessionId: gym.sessionId, exercises }));
    });
</script>

{#each gym.exercises as exercise (exercise.id)}
  <GymExercise sessionId={gym.sessionId} {exercise} {editing} {changed} />
{:else}
  <Empty text={t('gym.empty')}>
    {#if editing && gym.isOpen}
      <Button kind="primary" icon="star" busy={action.busy} onclick={fill}>{t('ready.fill')}</Button>
    {/if}
  </Empty>
{/each}
<ErrorBox error={action.error} />
{#if editing}
  <Button
    icon="STRONG"
    busy={action.busy}
    onclick={() => void router.push({ name: 'exercises', pick: (exercise) => void addOne(exercise) })}
  >
    {t('gym.exercise.add')}
  </Button>
{/if}
