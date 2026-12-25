import type { DataCounts } from '../../lib/ipc';

const KINDS = [
  'activities',
  'routes',
  'sets',
  'routines',
  'exercises',
  'plans',
  'goals',
  'habits',
  'stepDays',
] as const satisfies (keyof DataCounts)[];

/** The kinds of which there is something. */
export const counted = (counts: DataCounts) =>
  KINDS.map((kind) => [kind, counts[kind]] as const).filter(([, count]) => count > 0);

export const isEmpty = (counts: DataCounts) => counted(counts).length === 0;
