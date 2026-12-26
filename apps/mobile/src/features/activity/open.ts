import { fitness } from '../../lib/fitness.svelte';
import { t } from '../../lib/i18n';
import { offsetAt } from '../../lib/dates';
import {
  call,
  type ActiveSession,
  type ActivityType,
  type GymStartRequest,
  type GymWorkout,
  type OccurrenceRef,
} from '../../lib/ipc';

/** An open workout, and when Rust said how long it already lasts. */
export type Timed = { session: ActiveSession; readAt: number };

export const timed = (session: ActiveSession): Timed => ({ session, readAt: performance.now() });

/** The open timer or gym workout, or null. */
export async function openSession(): Promise<Timed | null> {
  const session = await call('session_current');
  return session && timed(session);
}

/** Longer ones are often a workout that was forgotten. */
export const LONG_MS = 12 * 3_600_000;

export const nameOf = (activity: { title: string | null; activityType: ActivityType }): string =>
  activity.title ?? t(`activity.${activity.activityType}`);

const utcOffsetMinutes = () => offsetAt(Date.now());

export async function startTimer(
  activityType: ActivityType,
  title: string | null,
  occurrence: OccurrenceRef | null = null,
) {
  await call('timer_start', { activityType, title, occurrence, utcOffsetMinutes: utcOffsetMinutes() });
  fitness.changed();
}

/** What a gym workout begins with. `exercises`: instead of those of the routine. */
type GymStart = Partial<Omit<GymStartRequest, 'utcOffsetMinutes'>>;

export async function startGym(start: GymStart) {
  await call('gym_start', {
    routineId: null,
    occurrence: null,
    exercises: null,
    title: null,
    sessionType: null,
    ...start,
    utcOffsetMinutes: utcOffsetMinutes(),
  });
  fitness.changed();
}

export const withGym = ({ session, readAt }: Timed, gym: GymWorkout): Timed => ({
  session: { ...session, gym },
  readAt,
});
