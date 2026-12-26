import type { IconName } from '../../lib/components/Icon.svelte';
import { t } from '../../lib/i18n';
import type { PersonalProfile, PersonalStep } from '../../lib/ipc';
import type { Route } from '../../lib/router.svelte';
import { summary } from './steps';

const ICONS: Record<PersonalStep, IconName> = {
  GOALS: 'target',
  LEVEL: 'chart',
  BODY: 'profile',
  MUSCLES: 'STRONG',
  ACTIVITIES: 'activity',
  EQUIPMENT: 'list',
  SCHEDULE: 'calendar',
  REMINDER: 'bell',
  HEALTH: 'HEART',
  RESULT: 'done',
};

/** Each value with its own screen to change it. */
export const rows = (steps: PersonalStep[], profile: PersonalProfile) =>
  steps.map((step) => ({
    label: t(`personal.${step}.name`),
    note: summary(step, profile),
    icon: ICONS[step],
    route: (step === 'HEALTH'
      ? { name: 'health' }
      : { name: 'personalize', step, queue: [], total: 1 }) satisfies Route as Route,
  }));
