<script lang="ts">
  import Icon from '../../lib/components/Icon.svelte';
  import { plural, t } from '../../lib/i18n';
  import type { GymWorkout } from '../../lib/ipc';
  import { duration, exerciseName } from '../../lib/values';
  import ExerciseThumb from './ExerciseThumb.svelte';

  /** `fresh`: the workout has just ended. Only what was done is here, and nothing that is unknown. */
  let { gym, activeMs, fresh }: { gym: GymWorkout; activeMs: number; fresh: boolean } = $props();
  const completed = $derived(gym.exercises.filter(({ isComplete }) => isComplete).length);
  const sets = $derived(gym.exercises.reduce((sum, one) => sum + one.sets.length, 0));
</script>

<div class="flex flex-col gap-5 glow p-6">
  {#if fresh}
    <p role="status" class="flex items-center gap-2 text-lg font-semibold">
      <Icon name="done" />{t('guided.summary')}
    </p>
  {/if}
  <dl class="flex flex-col gap-4">
    <div>
      <dt>{t('activity.length')}</dt>
      <dd class="metric">{duration(activeMs)}</dd>
    </div>
    <div class="grid grid-cols-[repeat(auto-fit,minmax(min(100%,8rem),1fr))] gap-4">
      <div>
        <dt class="text-sm">{t('guided.summary.exercises')}</dt>
        <dd class="text-2xl font-bold tabular-nums">{completed}</dd>
      </div>
      <div>
        <dt class="text-sm">{t('guided.summary.sets')}</dt>
        <dd class="text-2xl font-bold tabular-nums">{sets}</dd>
      </div>
    </div>
  </dl>
</div>
{#if gym.exercises.length}
  <ul class="overflow-hidden card" aria-label={t('gym.exercises')}>
    {#each gym.exercises as exercise (exercise.id)}
      <li class="flex items-center gap-3 border-b border-line px-4 py-3 last:border-b-0">
        {#if !exercise.exercise.isCustom}<ExerciseThumb name={exercise.exercise.name} />{/if}
        <p class="min-w-0 flex-1">
          <span class="block font-semibold">{exerciseName(exercise.exercise)}</span>
          <span class="block text-sm text-muted">
            {#if exercise.isComplete || !exercise.targetSets}
              {plural('count.sets', exercise.sets.length)}
            {:else}
              {t('guided.summary.part', { done: exercise.sets.length, count: exercise.targetSets })}
            {/if}
          </span>
        </p>
        {#if exercise.isComplete}
          <span class="flex items-center gap-1 text-sm font-medium text-accent-ink">
            <Icon name="done" size={18} /><span class="sr-only">{t('guided.done')}</span>
          </span>
        {/if}
      </li>
    {/each}
  </ul>
{/if}
