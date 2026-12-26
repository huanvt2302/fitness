import { formatNumber, plural, t } from '../../lib/i18n';
import type { Goal, GoalKind } from '../../lib/ipc';
import { readNumber, readThousands, wrong, writeThousands } from '../../lib/values';

export const KINDS: GoalKind[] = ['WEEKLY_WORKOUTS', 'WEEKLY_MINUTES', 'WEEKLY_RUN_DISTANCE'];

/** Workouts, minutes or metres. */
export function amount(kind: GoalKind, value: number): string {
  if (kind === 'WEEKLY_WORKOUTS') return plural('count.workouts', value);
  if (kind === 'WEEKLY_MINUTES') return t('plan.minutes', { count: formatNumber(value) });
  return `${formatNumber(value / 1000, 2)} km`;
}

/** The present week, such as `2 of 3 workouts`. */
export function goalText({ kind, target, paused, weeks }: Goal): string {
  const value = weeks.at(-1)?.value ?? 0;
  const shown = kind === 'WEEKLY_RUN_DISTANCE' ? formatNumber(value / 1000, 2) : formatNumber(value);
  const text = t('goals.value', { value: shown, target: amount(kind, target) });
  return paused ? `${text} · ${t('goals.paused')}` : text;
}

/** How much of the present week is done, 0 to 1. The ring shows the first goal that is not paused. */
export function weekShare(goals: Goal[]): number | undefined {
  const goal = goals.find(({ paused }) => !paused);
  return goal && Math.min((goal.weeks.at(-1)?.value ?? 0) / goal.target, 1);
}

export function readTarget(kind: GoalKind, text: string): number {
  const read = kind === 'WEEKLY_RUN_DISTANCE' ? readThousands : readNumber;
  const target = read(text, 'target');
  if (target === null) throw wrong('target', 'required');
  return target;
}

export const writeTarget = ({ kind, target }: Goal): string =>
  kind === 'WEEKLY_RUN_DISTANCE' ? writeThousands(target) : String(target);
