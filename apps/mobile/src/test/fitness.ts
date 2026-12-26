import { today } from '../lib/dates';
import type {
  Companion,
  CoachReview,
  PersonalProfile,
  PersonalView,
  Program,
  ActiveSession,
  Activity,
  ActivityDetail,
  CoachView,
  CoachWorkoutReview,
  Exercise,
  GymSuggestion,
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
  isComplete: false,
  suggestedReps: 8,
  suggestedWeightG: 60_000,
  ...changes,
});

export const gym = (...exercises: WorkoutExercise[]): GymWorkout => ({
  sessionId: 's1',
  isOpen: true,
  sessionType: null,
  currentExerciseId: null,
  exercises,
  restEndsAtMs: null,
});

const ready = { targetSets: 3, targetReps: 10, restSeconds: 90, weightG: null };
export const suggestion = (changes: Partial<GymSuggestion> = {}): GymSuggestion => ({
  occurrence: null,
  title: null,
  program: 'BUILD',
  workouts: [
    {
      routineId: null,
      name: null,
      kind: 'FULL_A',
      exercises: [
        { ...ready, exercise: squat, weightG: 40_000 },
        { ...ready, exercise: bench },
      ],
    },
    { routineId: null, name: null, kind: 'UPPER', exercises: [{ ...ready, exercise: bench }] },
  ],
  ...changes,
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
  sessionType: null,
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
  quickLog: null,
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

export const personalProfile = (changes: Partial<PersonalProfile> = {}): PersonalProfile => ({
  sex: 'FEMALE',
  age: 36,
  heightCm: 171,
  weightG: 65_500,
  level: 'BEGINNER',
  goals: ['MUSCLE'],
  muscles: ['CHEST'],
  activities: ['GYM'],
  equipment: 'GYM',
  minutes: 45,
  weekdays: [1, 4],
  workoutTime: '18:00',
  reminderMinutes: 30,
  ...changes,
});

/** Everything is entered, so nothing opens by itself. */
export const personalView = (changes: Partial<PersonalView> = {}): PersonalView => ({
  profile: personalProfile(),
  step: 'RESULT',
  isFinished: true,
  bmi: { tenths: 224, class: 'NORMAL' },
  missing: [],
  ...changes,
});

export const companion = (changes: Partial<Companion> = {}): Companion => ({
  level: 2,
  days: 1,
  daysNeeded: 2,
  streak: 0,
  color: 0,
  colors: [1, 2, 4, 8, 12],
  path: [
    { species: 'FOX', stage: 1, level: 1 },
    { species: 'FOX', stage: 2, level: 4 },
    { species: 'WOLF', stage: 1, level: 13 },
  ],
  form: { species: 'FOX', stage: 1, level: 1 },
  next: { species: 'FOX', stage: 2, level: 4 },
  isNew: false,
  ...changes,
});

export const programs: Program[] = [
  {
    key: 'BUILD',
    isSuggested: true,
    classes: ['UNDER', 'NORMAL'],
    days: [
      {
        weekday: 1,
        kind: 'FULL_A',
        exercises: [{ exercise: 'back-squat', sets: 3, reps: 10, restSeconds: 90 }],
      },
    ],
  },
  { key: 'GENTLE', isSuggested: false, classes: ['OVER', 'HIGH'], days: [] },
];

export const coachView = (changes: Partial<CoachView> = {}): CoachView => ({
  agreement: null,
  profile: null,
  plan: null,
  planned: 0,
  done: 0,
  workouts: [],
  ...changes,
});

export const workoutReview = (changes: Partial<CoachWorkoutReview> = {}): CoachWorkoutReview => ({
  sent: { service: 'Google', language: 'EN', profile: null, minutes: 40, exercises: [], planned: 4, done: 3 },
  review: null,
  canUse: false,
  isUsed: false,
  ...changes,
});

export const coached: Partial<CoachView> = {
  agreement: { service: 'Google', afterEachWorkout: false },
  profile: {
    heightCm: 171,
    weightG: 65_500,
    goal: 'MUSCLE',
    level: 'BEGINNER',
    equipment: 'GYM',
    minutes: 45,
    weekdays: [1, 4],
  },
  plan: {
    summary: 'Start light.',
    progression: 'Add a little each week.',
    startDate: '2026-12-07',
    endDate: '2027-01-03',
    localTime: '18:00',
    days: [
      {
        weekday: 1,
        focus: 'Whole body',
        routine: {
          id: 'r9',
          name: 'Day A',
          exercises: [{ exerciseId: 'squat', targetSets: 3, targetReps: 8, restSeconds: 90 }],
        },
        weights: [{ exerciseId: 'squat', weightG: 62_500 }],
      },
    ],
  },
  planned: 4,
  done: 3,
};
export const coachWorkouts = [{ sessionId: 'a1', title: 'Day A', date: '2026-12-21', isReviewed: true }];

export const coachReview: CoachReview = {
  summary: 'A good workout.',
  wentWell: ['All sets done'],
  toImprove: ['Rest a little longer'],
  changes: [
    { exercise: 'back-squat', sets: 4, reps: 8, restSeconds: 120, weightG: 62_500, reason: 'It went well' },
  ],
};
