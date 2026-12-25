<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import { t } from '../../lib/i18n';
  import { call, type Exercise, type GymWorkout } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import GymExercise from './GymExercise.svelte';

  type Props = { gym: GymWorkout; editing: boolean; changed: (gym: GymWorkout) => void };
  let { gym, editing, changed }: Props = $props();
  const action = new Action();

  const add = (exercise: Exercise) =>
    action.run(async () => {
      changed(await call('gym_exercise_add', { sessionId: gym.sessionId, exerciseId: exercise.id }));
    });
</script>

{#each gym.exercises as exercise (exercise.id)}
  <GymExercise sessionId={gym.sessionId} {exercise} {editing} {changed} />
{:else}
  <Empty text={t('gym.empty')} />
{/each}
<ErrorBox error={action.error} />
{#if editing}
  <Button
    icon="STRONG"
    busy={action.busy}
    onclick={() => void router.push({ name: 'exercises', pick: (exercise) => void add(exercise) })}
  >
    {t('gym.exercise.add')}
  </Button>
{/if}
