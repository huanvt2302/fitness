<script lang="ts">
  import Button from '../../lib/components/Button.svelte';
  import { t } from '../../lib/i18n';
  import type { GymSuggestion } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { exerciseName } from '../../lib/values';
  import ExerciseThumb from './ExerciseThumb.svelte';
  import { countText, titleOf } from './ready';

  /** For a day without a planned workout. `blocked`: something else is open. */
  let { suggestion, blocked }: { suggestion: GymSuggestion; blocked: boolean } = $props();
  const exercises = $derived(suggestion.workouts[0]?.exercises ?? []);
</script>

<div class="flex flex-col gap-3 card p-4">
  <div>
    <p class="text-sm text-muted">{t('ready.card')}</p>
    <p class="text-lg font-semibold tracking-tight">{titleOf(suggestion)}</p>
    <p class="text-sm text-muted">
      {countText(exercises.length)}: {exercises.map(({ exercise }) => exerciseName(exercise)).join(', ')}
    </p>
  </div>
  <div class="flex flex-wrap gap-2">
    {#each exercises.slice(0, 5) as { exercise }, i (i)}
      {#if !exercise.isCustom}<ExerciseThumb name={exercise.name} />{/if}
    {/each}
  </div>
  {#if !blocked}
    <Button kind="primary" onclick={() => void router.push({ name: 'gym-ready' })}>{t('ready.see')}</Button>
  {/if}
</div>
