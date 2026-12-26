import { formatNumber, t, weekdayName } from '../../lib/i18n';
import type { PersonalProfile, PersonalStep } from '../../lib/ipc';
import { kilograms } from '../../lib/values';

/** In the order of the flow. The result only shows. */
export const STEPS: PersonalStep[] = [
  'GOALS',
  'LEVEL',
  'BODY',
  'MUSCLES',
  'ACTIVITIES',
  'EQUIPMENT',
  'SCHEDULE',
  'REMINDER',
  'HEALTH',
];

export const following = (step: PersonalStep): PersonalStep => STEPS[STEPS.indexOf(step) + 1] ?? 'RESULT';
export const progress = (step: PersonalStep) =>
  t('personal.progress', { at: Math.max(STEPS.indexOf(step), 0) + 1, total: STEPS.length });

export const DAYS_FOR: Record<string, number[]> = {
  '2': [1, 4],
  '3': [1, 3, 5],
  '4': [1, 2, 4, 5],
  '5': [1, 2, 3, 5, 6],
  '6': [1, 2, 3, 4, 5, 6],
};

/** The values of a step in words, or that there are none. */
export function summary(step: PersonalStep, of: PersonalProfile): string {
  const parts: (string | null)[] = {
    GOALS: () => of.goals.map((goal) => t(`coach.goal.${goal}`)),
    LEVEL: () => [of.level && t(`coach.level.${of.level}`)],
    BODY: () => [
      of.sex && t(`personal.sex.${of.sex}`),
      of.age === null ? null : t('personal.age.value', { age: of.age }),
      of.heightCm === null ? null : `${formatNumber(of.heightCm)} cm`,
      of.weightG === null ? null : kilograms(of.weightG),
    ],
    MUSCLES: () => of.muscles.map((muscle) => t(`muscle.${muscle}`)),
    ACTIVITIES: () => of.activities.map((type) => t(`activity.${type}`)),
    EQUIPMENT: () => [
      of.equipment && t(`coach.equipment.${of.equipment}`),
      of.minutes === null ? null : t('personal.minutes.value', { count: of.minutes }),
    ],
    SCHEDULE: () => of.weekdays.map(weekdayName),
    REMINDER: () => [of.workoutTime, reminderText(of.reminderMinutes)],
    HEALTH: () => [t('personal.HEALTH.note')],
    RESULT: () => [],
  }[step]();
  return parts.filter(Boolean).join(', ') || t('personal.none');
}

export const reminderText = (minutes: number | null) =>
  minutes === null
    ? t('personal.reminder.none')
    : minutes === 0
      ? t('personal.reminder.now')
      : t('personal.reminder.before', { count: minutes });
