import { today } from '../lib/dates';
import type {
  ActiveSession,
  Activity,
  ActivityDetail,
  Exercise,
  GymWorkout,
  HealthStatus,
  PlannedWorkout,
  WorkoutExercise,
} from '../lib/ipc';

/** Invented records, as Rust sends them. */

export const bench: Exercise = {
  id: 'bench',
  name: 'barbell-bench-press',
  muscleGroup: 'CHEST',
  isCustom: false,
};
export const squat: Exercise = { id: 'squat', name: 'back-squat', muscleGroup: 'LEGS', isCustom: false };
export const own: Exercise = { id: 'own', name: 'Wall sit', muscleGroup: 'LEGS', isCustom: true };

export const inWorkout = (exercise: Exercise, changes: Partial<WorkoutExercise> = {}): WorkoutExercise => ({
  id: `in-${exercise.id}`,
  exercise,
  targetSets: 3,
  targetReps: 8,
  restSeconds: 90,
  sets: [],
  suggestedReps: 8,
  suggestedWeightG: 60_000,
  ...changes,
});

export const gym = (...exercises: WorkoutExercise[]): GymWorkout => ({
  sessionId: 's1',
  isOpen: true,
  exercises,
  restEndsAtMs: null,
});

export const session = (changes: Partial<ActiveSession> = {}): ActiveSession => ({
  sessionId: 's1',
  source: 'TIMER',
  activityType: 'WALKING',
  title: null,
  state: 'RECORDING',
  startedAtMs: 0,
  activeMs: 65_000,
  timeUncertain: false,
  occurrence: null,
  gym: null,
  ...changes,
});

export const activity = (changes: Partial<Activity> = {}): Activity => ({
  id: 'a1',
  activityType: 'RUNNING',
  source: 'MANUAL',
  sourceApp: null,
  title: 'Morning run',
  startedAtMs: Date.parse('2027-01-04T00:30:15.250Z'),
  endedAtMs: Date.parse('2027-01-04T01:00:45.750Z'),
  utcOffsetMinutes: 420,
  activeMs: 1_830_500,
  distanceM: 5_000.4,
  avgHeartRateBpm: null,
  notes: null,
  supersededBy: null,
  ...changes,
});

export const detail = (
  changes: Partial<Activity> = {},
  more: Partial<ActivityDetail> = {},
): ActivityDetail => ({
  activity: activity(changes),
  edit: 'ALL',
  canDelete: true,
  paceSPerKm: null,
  occurrence: null,
  gym: null,
  ...more,
});

export const planned = (changes: Partial<PlannedWorkout> = {}): PlannedWorkout => ({
  occurrence: { scheduleId: 'p1', originalDate: today() },
  title: 'Leg day',
  activityType: 'GYM',
  routineId: 'r1',
  date: today(),
  localTime: '18:00',
  plannedMinutes: 45,
  isMoved: false,
  status: 'PLANNED',
  sessionId: null,
  ...changes,
});

/** One day of a plan with these workouts. */
export const planOf =
  (...workouts: PlannedWorkout[]) =>
  () => ({ today: today(), days: [{ date: today(), restScheduleId: null, workouts }] });

export const healthStatus = (changes: Partial<HealthStatus> = {}): HealthStatus => ({
  availability: 'AVAILABLE',
  link: 'NOT_CONNECTED',
  granted: [],
  lastSyncMs: null,
  lastSyncFailed: false,
  importedSessions: 0,
  importedStepDays: 0,
  sources: [],
  ...changes,
});
