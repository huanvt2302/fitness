import type { Action } from '../../lib/action.svelte';
import { fieldText } from '../../lib/errors';
import type { Exercise, ReadyExercise, RoutineExercise } from '../../lib/ipc';
import { readNumber } from '../../lib/values';

const LIMITS = { targetSets: [1, 20], targetReps: [1, 1000], restSeconds: [0, 900] } as const;
export type Target = keyof typeof LIMITS;
export const LABELS = {
  targetSets: 'gym.targetSets',
  targetReps: 'gym.targetReps',
  restSeconds: 'gym.restSeconds',
} as const;
export const TARGETS = Object.keys(LABELS) as Target[];

/** An exercise that the person is changing. The numbers are as they were typed. */
export type Row = { key: number; exercise: Exercise } & Record<Target, string>;

let lastKey = 0;
const written = (value: number | null | undefined) => (value == null ? '' : String(value));

export const rowOf = (
  exercise: Exercise,
  target: Partial<Record<Target, number | null>> | undefined,
): Row => ({
  key: ++lastKey,
  exercise,
  targetSets: written(target?.targetSets),
  targetReps: written(target?.targetReps),
  restSeconds: written(target?.restSeconds),
});

/** What an exercise begins with that the person adds. */
export const USUAL = { targetSets: 3, targetReps: 10, restSeconds: 90 };

/** Rust names the wrong field, but not the row. */
export function errorOf(action: Action, row: Row, target: Target): string | undefined {
  const [least, most] = LIMITS[target];
  const text = row[target].trim();
  const value = Number(text);
  const isWrong = text !== '' && !(Number.isInteger(value) && value >= least && value <= most);
  return isWrong ? fieldText(action.error, target) : undefined;
}

export const read = (rows: Row[]): RoutineExercise[] =>
  rows.map((row) => ({
    exerciseId: row.exercise.id,
    targetSets: readNumber(row.targetSets, 'targetSets'),
    targetReps: readNumber(row.targetReps, 'targetReps'),
    restSeconds: readNumber(row.restSeconds, 'restSeconds'),
  }));

export const toRoutine = (ready: ReadyExercise): RoutineExercise => ({
  exerciseId: ready.exercise.id,
  targetSets: ready.targetSets,
  targetReps: ready.targetReps,
  restSeconds: ready.restSeconds,
});

export function reorder(rows: Row[], from: number, to: number) {
  const [row] = rows.splice(from, 1);
  if (row) rows.splice(to, 0, row);
}
