<script lang="ts">
  import Ring from '../../lib/components/Ring.svelte';
  import { t } from '../../lib/i18n';
  import type { WorkoutExercise } from '../../lib/ipc';
  import { limitedText } from '../../lib/text';
  import { clock, exerciseName } from '../../lib/values';
  import ExerciseThumb from './ExerciseThumb.svelte';
  import { setLabel } from './guided';

  /** `left` and `total` in seconds. `next`: what comes after the rest. */
  let { left, total, next }: { left: number; total: number; next: WorkoutExercise } = $props();
</script>

<div class="flex flex-1 flex-col items-center justify-center gap-4 text-center">
  <h1 tabindex="-1" class="text-2xl font-bold tracking-tight outline-none">{t('gym.rest')}</h1>
  <!-- The ring does not grow with the text of the phone, so its number has a limit. "15:00" still fits. -->
  <Ring share={left / total} size={232}>
    <span
      role="timer"
      aria-live="off"
      class="leading-none font-bold tracking-tighter tabular-nums"
      style:font-size={limitedText(60, 66)}
    >
      {clock(left * 1000)}
    </span>
  </Ring>
  <div class="flex max-w-full items-center gap-3 text-left">
    {#if !next.exercise.isCustom}<ExerciseThumb name={next.exercise.name} />{/if}
    <p class="min-w-0">
      <span class="block text-sm text-muted">{t('guided.rest.then')}</span>
      <span class="block font-semibold">{exerciseName(next.exercise)}</span>
      <span class="block text-sm">{setLabel(next)}</span>
    </p>
  </div>
</div>
