import { t } from '../../lib/i18n';
import type { GymWorkout, WorkoutExercise } from '../../lib/ipc';

/** The set that comes next: "Set 2 of 3". */
export function setLabel({ sets, targetSets }: WorkoutExercise): string {
  const number = sets.length + 1;
  return targetSets && number <= targetSets
    ? t('guided.set', { number, count: targetSets })
    : t('gym.set.next', { number });
}

/** The set that was completed last, of these exercises. */
export const lastSet = (exercises: WorkoutExercise[]) =>
  exercises
    .flatMap((exercise) => exercise.sets.map((set) => ({ ...set, exercise })))
    .reduce<{ id: string; completedAtMs: number; exercise: WorkoutExercise } | undefined>(
      (last, set) => (last && last.completedAtMs > set.completedAtMs ? last : set),
      undefined,
    );

/** The next exercise that is not completed, from the start again after the last one. */
export function nextOpen({ exercises }: GymWorkout, from: number): WorkoutExercise | undefined {
  return [...exercises.slice(from + 1), ...exercises.slice(0, from + 1)].find((one) => !one.isComplete);
}

/** How much of an exercise is done, 0 to 1. */
export const share = ({ sets, targetSets }: WorkoutExercise): number =>
  Math.min(sets.length / (targetSets || 1), 1);
