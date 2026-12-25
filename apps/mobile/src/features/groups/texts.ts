import { addDays, today } from '../../lib/dates';
import { formatDay, t } from '../../lib/i18n';
import type { Challenge, ChallengeKind, GoalKind, GroupDetail, GroupEvent, UserCard } from '../../lib/ipc';
import { amount } from '../progress/goals';

export const KINDS: ChallengeKind[] = ['WORKOUTS', 'ACTIVE_MINUTES', 'RUN_DISTANCE'];

/** The unit is the one of the weekly goal of the same kind. */
export const goalKind = {
  WORKOUTS: 'WEEKLY_WORKOUTS',
  ACTIVE_MINUTES: 'WEEKLY_MINUTES',
  RUN_DISTANCE: 'WEEKLY_RUN_DISTANCE',
} as const satisfies Record<ChallengeKind, GoalKind>;

/** The operator can remove a name. */
export const groupName = (name: string | null | undefined): string => name ?? t('group.noName');

export const valueText = (kind: ChallengeKind, value: number): string => amount(goalKind[kind], value);

const day = (date: string) => formatDay(date, { day: 'numeric', month: 'short', year: 'numeric' });
export const daysText = ({ startDate, endDate }: Challenge): string =>
  t('challenge.days', { from: day(startDate), to: day(endDate) });

/** Numbers can be shared until three days after the end. */
export const isOver = ({ endDate }: Challenge): boolean => addDays(endDate, 3) < today();
export const hasBegun = ({ startsAtMs }: GroupEvent): boolean => startsAtMs <= Date.now();

export const myself = (group: GroupDetail): UserCard | undefined =>
  group.members.find(({ relationship }) => relationship.kind === 'MYSELF')?.user;
