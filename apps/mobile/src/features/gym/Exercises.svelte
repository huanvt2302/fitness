<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { Source } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call, type Exercise, type MuscleGroup } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { exerciseName } from '../../lib/values';
  import ExerciseForm from './ExerciseForm.svelte';
  import ExerciseThumb from './ExerciseThumb.svelte';
  import { MUSCLES } from './muscles';

  /** `pick`: the screen closes with the chosen exercise. */
  type Props = { pick?: ((exercise: Exercise) => void) | undefined; first?: MuscleGroup | undefined };
  let { pick, first }: Props = $props();
  const source = new Source(() => call('exercise_list'));
  const choosing = new Action();
  let query = $state('');
  let adding = $state(false);

  /** Found without accents too, as people type on a phone. */
  const plain = (text: string) =>
    text
      .toLowerCase()
      .replaceAll('đ', 'd')
      .normalize('NFD')
      .replace(/\p{Diacritic}/gu, '');
  const groups = $derived(
    [...MUSCLES]
      .sort((a, b) => Number(b === first) - Number(a === first))
      .map((muscle) => ({
        muscle,
        exercises: (source.value ?? [])
          .filter(
            (item) => item.muscleGroup === muscle && plain(exerciseName(item)).includes(plain(query.trim())),
          )
          .sort((a, b) => exerciseName(a).localeCompare(exerciseName(b))),
      }))
      .filter((group) => group.exercises.length),
  );

  const choose = (exercise: Exercise) =>
    choosing.run(async () => {
      if (!pick) return router.push({ name: 'exercise', id: exercise.id });
      const screen = router.screen;
      await router.close(screen);
      pick(exercise);
    });
</script>

<Screen title={pick ? t('gym.exercises.pick') : t('gym.exercises')}>
  <Field label={t('gym.exercises.search')} bind:value={query} type="search" enterkeyhint="search" plain />
  {#if adding}
    <Section title={t('gym.exercise.new')}>
      <ExerciseForm
        name={query.trim()}
        saved={(exercise) => {
          adding = false;
          if (pick) void choose(exercise);
        }}
      />
    </Section>
  {:else}
    <Button onclick={() => (adding = true)}>{t('gym.exercise.new')}</Button>
  {/if}
  <Loaded {source}>
    <div role="status">
      {#if !groups.length}<Empty text={t('gym.exercises.empty')} />{/if}
    </div>
    {#each groups as { muscle, exercises } (muscle)}
      <Section title={t(`muscle.${muscle}`)}>
        <ul class="overflow-hidden card">
          {#each exercises as exercise (exercise.id)}
            <li class="border-b border-line last:border-b-0">
              <button
                type="button"
                class="flex min-h-12 w-full items-center gap-3 px-4 py-3 text-left font-medium active:bg-accent-soft"
                onclick={() => choose(exercise)}
              >
                {#if !exercise.isCustom}<ExerciseThumb name={exercise.name} />{/if}
                <span class="min-w-0 flex-1">
                  {exerciseName(exercise)}
                  {#if exercise.isCustom}
                    <span class="block text-sm font-normal text-muted">{t('gym.exercise.own')}</span>
                  {/if}
                </span>
                <span class="text-muted"><Icon name="next" size={18} /></span>
              </button>
            </li>
          {/each}
        </ul>
      </Section>
    {/each}
  </Loaded>
</Screen>
