import { plural, t } from '../../lib/i18n';
import type { GymSuggestion, ReadyWorkout } from '../../lib/ipc';

export const nameOf = ({ name, kind }: ReadyWorkout): string =>
  name ?? (kind ? t(`program.day.${kind}`) : t('activity.GYM'));

/** The planned title belongs to the first workout. */
export function titleOf({ title, workouts }: GymSuggestion, chosen = 0): string {
  const workout = workouts[chosen];
  if (title && chosen === 0) return title;
  return workout ? nameOf(workout) : t('activity.GYM');
}

export const countText = (count: number): string => plural('ready.count', count);
