<script lang="ts" module>
  import type { CoachDayDraft, CoachPlanDay, Exercise } from '../../lib/ipc';

  type Row = { key: string; picture: string | null; name: string; targets: string; next: string | null };
  type Day = { weekday: number; name: string; focus: string; rows: Row[] };
</script>

<script lang="ts">
  import { t, weekdayName } from '../../lib/i18n';
  import { exerciseName, kilograms } from '../../lib/values';
  import ExerciseThumb from '../gym/ExerciseThumb.svelte';
  import { builtInName, targetText } from './texts';

  /** Days of a saved plan with the `exercises` of this phone, or of one that the AI proposes. */
  type Props = { days: (CoachPlanDay | CoachDayDraft)[]; exercises?: Exercise[] };
  let { days, exercises = [] }: Props = $props();

  const read = (day: CoachPlanDay | CoachDayDraft): Day =>
    'routine' in day
      ? {
          weekday: day.weekday,
          name: day.routine.name,
          focus: day.focus,
          // As in the list of routines, one that was removed from the exercises is left out.
          rows: day.routine.exercises.flatMap((row) => {
            const next = day.weights.find((weight) => weight.exerciseId === row.exerciseId);
            const exercise = exercises.find(({ id }) => id === row.exerciseId);
            if (!exercise) return [];
            return {
              key: row.exerciseId,
              picture: exercise.isCustom ? null : exercise.name,
              name: exerciseName(exercise),
              targets: targetText(row.targetSets, row.targetReps, row.restSeconds),
              next: next ? kilograms(next.weightG) : null,
            };
          }),
        }
      : {
          weekday: day.weekday,
          name: day.name,
          focus: day.focus,
          rows: day.exercises.map((row) => ({
            key: row.exercise,
            picture: row.exercise,
            name: builtInName(row.exercise),
            targets: targetText(row.sets, row.reps, row.restSeconds),
            next: null,
          })),
        };
</script>

<ol class="flex flex-col gap-3">
  {#each days.map(read) as day (day.weekday)}
    <li class="flex flex-col gap-2 card p-4">
      <h3 class="font-bold">{weekdayName(day.weekday)}: {day.name}</h3>
      {#if day.focus}<p class="text-muted">{day.focus}</p>{/if}
      <ul class="flex flex-col gap-2">
        {#each day.rows as row (row.key)}
          <li class="flex items-center gap-3">
            {#if row.picture}<ExerciseThumb name={row.picture} />{/if}
            <div class="min-w-0 flex-1">
              <p class="font-medium">{row.name}</p>
              <p class="text-sm text-muted">{row.targets}</p>
              {#if row.next}<p class="text-sm">{t('coach.next', { weight: row.next })}</p>{/if}
            </div>
          </li>
        {/each}
      </ul>
    </li>
  {/each}
</ol>
