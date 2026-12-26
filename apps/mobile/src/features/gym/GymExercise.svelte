<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import { plural, t } from '../../lib/i18n';
  import { call, type GymSet, type GymWorkout, type WorkoutExercise } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { exerciseName, setText, writeThousands } from '../../lib/values';
  import ExerciseMotion from './ExerciseMotion.svelte';
  import { positions } from './pictures';
  import SetForm from './SetForm.svelte';

  type Props = {
    sessionId: string;
    exercise: WorkoutExercise;
    editing: boolean;
    changed: (gym: GymWorkout) => void;
  };
  let { sessionId, exercise, editing, changed }: Props = $props();

  const id = $props.id();
  const adding = new Action();
  const changing = new Action();
  const suggestion = ({ suggestedReps, suggestedWeightG }: WorkoutExercise) => ({
    reps: suggestedReps === null ? '' : String(suggestedReps),
    weight: writeThousands(suggestedWeightG),
  });
  const hasPictures = $derived(
    !exercise.exercise.isCustom && positions(exercise.exercise.name, null) !== undefined,
  );
  let next = $state(untrack(() => suggestion(exercise)));
  let opened = $state<string>();
  let old = $state({ reps: '', weight: '' });
  const name = $derived(exerciseName(exercise.exercise));

  /** The next suggestion depends on the sets, so it is filled in again after each change of them. */
  function show(gym: GymWorkout) {
    const now = gym.exercises.find((item) => item.id === exercise.id);
    if (now && now.suggestedReps !== null) next = suggestion(now);
    changed(gym);
  }

  const save = (setId: string | null, reps: number, weightG: number | null) =>
    call('gym_set_save', { sessionId, workoutExerciseId: exercise.id, setId, reps, weightG });

  function open(set: GymSet) {
    opened = opened === set.id ? undefined : set.id;
    old = { reps: set.reps === null ? '' : String(set.reps), weight: writeThousands(set.weightG) };
    changing.error = undefined;
  }

  const remove = (setId: string) =>
    changing.run(async () => {
      show(await call('gym_set_delete', { sessionId, setId }));
      opened = undefined;
      await router.refocus();
    });

  async function removeExercise() {
    const label = t('gym.exercise.remove', { name });
    const title = t('gym.exercise.remove.title', { name });
    if (!(await router.confirm(title, [t('gym.exercise.remove.text')], label))) return;
    await adding.run(async () => {
      changed(await call('gym_exercise_remove', { sessionId, workoutExerciseId: exercise.id }));
      await router.refocus();
    });
  }
</script>

<section aria-labelledby={id} class="flex flex-col gap-3 card p-4">
  <h2 {id} class="text-lg font-semibold tracking-tight">{name}</h2>
  {#if exercise.targetSets && exercise.targetReps}
    <p class="text-sm text-muted">
      {t('gym.target', { sets: exercise.targetSets, reps: plural('gym.set.reps', exercise.targetReps) })}
    </p>
  {/if}
  {#if hasPictures}
    <details>
      <summary class="flex min-h-12 items-center font-medium text-accent-ink">{t('motion.show')}</summary>
      <ExerciseMotion name={exercise.exercise.name} label={name} />
    </details>
  {/if}
  <ol class="flex flex-col">
    {#each exercise.sets as set, i (set.id)}
      {const text = $derived(t('gym.set', { number: i + 1, value: setText(set) }))}
      <li class="border-b border-line">
        {#if editing}
          <button
            type="button"
            class="flex min-h-12 w-full items-center justify-between gap-3 text-left"
            aria-expanded={opened === set.id}
            onclick={() => open(set)}
          >
            <span>{text}</span>
            <span class="text-sm text-accent-ink">{t('gym.set.change')}</span>
          </button>
          {#if opened === set.id}
            <div class="flex flex-col gap-3 pb-4">
              <SetForm
                action={changing}
                bind:reps={old.reps}
                bind:weight={old.weight}
                label={t('app.save')}
                save={async (reps, weightG) => {
                  show(await save(set.id, reps, weightG));
                  opened = undefined;
                }}
              />
              <Button kind="quiet" busy={changing.busy} onclick={() => remove(set.id)}>
                {t('gym.set.delete')}
              </Button>
            </div>
          {/if}
        {:else}
          <p class="py-2">{text}</p>
        {/if}
      </li>
    {/each}
  </ol>
  {#if editing}
    <p class="font-semibold">{t('gym.set.next', { number: exercise.sets.length + 1 })}</p>
    <SetForm
      action={adding}
      bind:reps={next.reps}
      bind:weight={next.weight}
      label={t('gym.set.done')}
      spoken={t('gym.set.done.label', { name })}
      save={async (reps, weightG) => show(await save(null, reps, weightG))}
    />
    <Button kind="quiet" busy={adding.busy} onclick={removeExercise}>
      {t('gym.exercise.remove', { name })}
    </Button>
  {/if}
</section>
