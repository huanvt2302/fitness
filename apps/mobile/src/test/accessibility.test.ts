import { waitFor } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import { today } from '../lib/dates';
import { messages, useLanguage, type Locale } from '../lib/i18n';
import type { GoalWeek } from '../lib/ipc';
import { router, type Route } from '../lib/router.svelte';
import { an, binh, challenge, closeApp, goBack, group, groupEvent, open, person, post, profile } from './app';
import {
  activity,
  bench,
  coached,
  coachReview,
  coachView,
  coachWorkouts,
  detail,
  gym,
  healthStatus,
  inWorkout,
  own,
  planned,
  session,
  workoutReview,
} from './fitness';

afterEach(closeApp);

const day = today();
const week: GoalWeek = {
  weekStart: day,
  value: 2,
  withoutDistance: 1,
  target: 3,
  paused: false,
  reached: false,
};
const set = { id: 'set', reps: 8, weightG: 60_000, completedAtMs: 0 };
const record = { sessionId: 's1', date: day, reps: 8, weightG: 60_000 };
const counts = {
  activities: 3,
  routes: 1,
  sets: 9,
  routines: 1,
  exercises: 1,
  plans: 1,
  goals: 1,
  habits: 1,
  stepDays: 7,
};
const workout = gym(inWorkout(bench, { sets: [set] }), inWorkout(own));
const summary = {
  sessionId: 'a1',
  title: null,
  startedAtMs: 0,
  endedAtMs: 600_000,
  utcOffsetMinutes: 420,
  activeMs: 600_000,
  distanceM: 2000,
  paceSPerKm: 300,
  counted: true,
};

const card = { id: 'g1', name: 'Lake runners', isOwner: true, memberCount: 2 };
const invite = { id: 'g2', name: null, owner: binh, memberCount: 3, invitedAtMs: 0 };
const shared = { user: an, value: 2, sharedAtMs: 0 };
const told = { id: 'n1', actor: binh, group: null, title: null, createdAtMs: 0, isNew: true };

/** One invented record of every kind, so that no part of a screen stays empty. */
const handlers = {
  group_list: () => ({
    lists: { groups: [card], invites: [invite], declined: [{ ...invite, id: 'g3' }] },
    savedAtMs: null,
  }),
  group_get: () => ({
    group: group({
      invited: [person('FRIEND')],
      challenges: [challenge({ numbers: [shared, { ...shared, user: binh }] })],
      events: [groupEvent({ answers: [{ user: an, answer: 'GOING' }] })],
    }),
    savedAtMs: null,
  }),
  group_posts: () => ({
    items: [post('p4', { group: { id: 'g1', name: 'Lake runners' } })],
    nextCursor: null,
  }),
  challenge_preview: () => ({ value: 3, leftOutImported: 2, withoutDistance: 1, isOpen: true }),
  notification_unread: () => ({ count: 120 }),
  notification_list: () => ({
    items: [
      { ...told, kind: 'FRIEND_REQUEST' as const, targetId: 'binh' },
      { ...told, id: 'n2', kind: 'GROUP_POST' as const, targetId: 'g1', group: { id: 'g1', name: null } },
    ],
    nextCursor: 'more',
  }),
  journey_get: () => ({
    months: [
      {
        month: day.slice(0, 7),
        workouts: 2,
        activeMs: 60_000,
        distanceM: 1000,
        withoutDistance: 1,
        milestones: [{ kind: 'FIRST_WORKOUT' as const, value: 1, date: day, sessionId: 'a1' }],
        photos: [{ postId: 'p1', mediaId: 'm1', width: 8, height: 6, date: day }],
      },
    ],
    nextBefore: null,
    photosReadAtMs: 0,
  }),
  widget_status: () => ({
    settings: { showCompanion: true, showWeek: true, showPlan: false },
    canAdd: true,
    placed: 0,
  }),
  profile_get: () => ({ ...person('FRIEND', true), bio: 'Runs', preferredActivities: [] }),
  friends_list: () => ({ items: [person('FRIEND', true)], nextCursor: 'more' }),
  friends_search: () => [person('NONE')],
  feed_list: () => ({ items: [post('p1'), post('p2')], nextCursor: 'more', savedAtMs: 0 }),
  post_list: () => ({ items: [post('p3', { author: an, visibility: 'FRIENDS' })], nextCursor: null }),
  post_get: ({ postId }: { postId: string }) => post(postId, { author: an, visibility: 'FRIENDS' }),
  comment_list: () => ({
    items: [{ id: 'c1', author: binh, body: 'Hi', createdAtMs: 0, canDelete: true }],
    nextCursor: null,
  }),
  profile_create: () => profile,
  activity_list: () => ({ items: [activity(), activity({ id: 'a2', title: null })], nextCursor: null }),
  activity_get: () => detail({ source: 'GPS' }, { gym: workout, paceSPerKm: 300 }),
  activity_origin: () => ({
    imported: {
      app: 'Watch',
      device: 'W1',
      deviceKind: 'WATCH' as const,
      importedAtMs: 0,
      removedAtSource: true,
    },
    same: [{ activity: activity({ id: 'a3' }), merged: true, counted: false }],
  }),
  coach_service: () => ({ service: 'Google', used: 2, limit: 10, isAdmin: true }),
  coach_get: () => coachView({ ...coached, workouts: coachWorkouts }),
  coach_review_get: () => workoutReview({ review: coachReview, canUse: true }),
  session_current: () => session({ source: 'GYM', activityType: 'GYM', gym: workout }),
  exercise_list: () => [bench, own],
  exercise_history: () => ({
    exercise: own,
    heaviest: record,
    mostReps: record,
    points: [1, 2].map((id) => ({
      sessionId: `${id}`,
      date: day,
      sets: 3,
      topReps: 8,
      topWeightG: 60_000,
    })),
  }),
  routine_list: () => [
    {
      id: 'r1',
      name: 'Monday mix',
      exercises: [{ exerciseId: 'own', targetSets: 3, targetReps: 8, restSeconds: 90 }],
    },
  ],
  schedule_get: () => ({
    id: 'p1',
    title: 'Leg day',
    activityType: 'GYM' as const,
    routineId: 'r1',
    isRestDay: false,
    startDate: day,
    endDate: null,
    localTime: '18:00',
    weekdays: [1],
    plannedMinutes: 45,
    reminderMinutesBefore: 30,
  }),
  plan_get: () => ({ today: day, days: [{ date: day, restScheduleId: 'rest', workouts: [planned()] }] }),
  analytics_get: () => ({
    periods: [
      { fromDate: day, toDate: day, workouts: 2, activeMs: 60_000, distanceM: 1000, withoutDistance: 1 },
    ],
    types: [{ activityType: 'RUNNING' as const, workouts: 2, activeMs: 60_000, distanceM: 1000 }],
    weeksInARow: 2,
    bestWeeksInARow: 3,
    records: [{ kind: 'LONGEST_RUN' as const, sessionId: 'a1', date: day, value: 5000 }],
    strength: [{ exercise: bench, heaviest: record, mostReps: record }],
  }),
  recap_get: () => ({
    years: [2026, 2025],
    recap: {
      year: 2026,
      soFar: true,
      workouts: 3,
      activeMs: 60_000,
      activeDays: 2,
      bestWeeksInARow: 1,
      months: [
        { month: 1, workouts: 1, activeMs: 30_000 },
        { month: 2, workouts: 2, activeMs: 30_000 },
      ],
      busiestMonth: 2,
      types: [{ activityType: 'SWIMMING' as const, workouts: 3, activeMs: 60_000, distanceM: null }],
      withoutDistance: 3,
      records: [{ kind: 'LONGEST_RUN' as const, sessionId: 'a1', date: day, value: 5000 }],
      gym: { sets: 2, setsWithoutWeight: 1, liftedG: 600_000, exercises: [{ exercise: bench, sets: 2 }] },
    },
  }),
  training_get: () => ({
    muscles: [{ muscleGroup: 'CHEST' as const, sets: 2 }],
    gymWeeks: [{ weekStart: day, sets: 2, setsWithoutWeight: 1, liftedG: 600_000 }],
    runWeeks: [{ weekStart: day, runs: 1, distanceM: 5000, paceSPerKm: 300 }],
    bestRuns: [{ kilometres: 5, activeMs: 1_500_000, sessionId: 'a1', date: day }],
  }),
  goal_list: () => ({
    today: day,
    goals: [{ kind: 'WEEKLY_WORKOUTS' as const, target: 3, paused: false, weeks: [week] }],
    habits: [
      {
        id: 'h1',
        name: 'Stretch',
        daysPerWeek: 3,
        checkedDates: [day],
        weeks: [{ weekStart: day, days: 1 }],
      },
    ],
  }),
  health_status: () =>
    healthStatus({
      link: 'CONNECTED',
      granted: ['EXERCISE', 'STEPS'],
      importedSessions: 2,
      sources: [{ name: 'Watch', device: 'W1', deviceKind: 'WATCH', sessions: 2, lastStartedAtMs: 0 }],
    }),
  health_steps: () => [{ localDate: day, steps: 4000 }],
  run_list: () => ({ items: [summary], nextCursor: null }),
  run_get: () => ({
    gapMs: 1000,
    noSignalMs: 1000,
    splits: [{ position: 1, distanceM: 1000, activeMs: 300_000, paceSPerKm: 300, hasGap: false }],
    routeDeleted: false,
  }),
  run_route: () => ({
    state: 'AVAILABLE' as const,
    shape: {
      lines: [
        [
          [1, 1],
          [9, 9],
        ],
      ] as [number, number][][],
      start: null,
      end: null,
    },
  }),
  data_overview: () => ({ counts, imported: 2, firstDate: day, databaseBytes: 1, lastExportAtMs: 0 }),
  problem_list: () => [{ atMs: 0, appVersion: '1.0.0', source: 'APP' as const, place: 'src/run.rs:1:2' }],
};

/** The type check fails when a route is missing here. */
const routes: { [Name in Route['name']]: Extract<Route, { name: Name }> | Route } = {
  feed: { name: 'feed' },
  friends: { name: 'friends' },
  activity: { name: 'activity' },
  profile: { name: 'profile' },
  compose: { name: 'compose' },
  search: { name: 'search' },
  invite: { name: 'invite' },
  'edit-profile': { name: 'edit-profile' },
  settings: { name: 'settings' },
  appearance: { name: 'appearance' },
  terms: { name: 'terms' },
  post: { name: 'post', id: 'p1' },
  'edit-post': { name: 'edit-post', id: 'p1' },
  person: { name: 'person', id: 'binh' },
  people: { name: 'people', filter: 'CLOSE_FRIENDS' },
  report: { name: 'report', kind: 'POST', id: 'p1' },
  delete: { name: 'delete', what: 'account' },
  session: { name: 'session' },
  activities: { name: 'activities' },
  'timer-start': { name: 'timer-start' },
  routines: { name: 'routines' },
  plan: { name: 'plan' },
  reminders: { name: 'reminders' },
  progress: { name: 'progress' },
  goals: { name: 'goals' },
  recap: { name: 'recap' },
  training: { name: 'training' },
  coach: { name: 'coach' },
  'coach-new': { name: 'coach-new' },
  personal: { name: 'personal' },
  personalize: { name: 'personalize', step: 'MUSCLES' },
  programs: { name: 'programs' },
  privacy: { name: 'privacy' },
  account: { name: 'account' },
  companion: { name: 'companion' },
  program: { name: 'program', key: 'BUILD' },
  run: { name: 'run' },
  runs: { name: 'runs' },
  'run-battery': { name: 'run-battery' },
  health: { name: 'health' },
  data: { name: 'data' },
  'data-export': { name: 'data-export' },
  'data-import': { name: 'data-import' },
  problems: { name: 'problems' },
  'activity-view': { name: 'activity-view', id: 'a1' },
  'quick-log': { name: 'quick-log', id: null },
  exercise: { name: 'exercise', id: 'own' },
  'activity-edit': { name: 'activity-edit', id: 'a1' },
  'routine-edit': { name: 'routine-edit', id: 'r1' },
  exercises: { name: 'exercises' },
  'plan-edit': { name: 'plan-edit', id: 'p1' },
  groups: { name: 'groups' },
  group: { name: 'group', id: 'g1' },
  'group-edit': { name: 'group-edit', id: null },
  'group-people': { name: 'group-people', id: 'g1' },
  challenge: { name: 'challenge', groupId: 'g1', id: 'c1' },
  'challenge-new': { name: 'challenge-new', groupId: 'g1' },
  event: { name: 'event', groupId: 'g1', id: 'e1' },
  'event-edit': { name: 'event-edit', groupId: 'g1', id: null },
  notifications: { name: 'notifications' },
  journey: { name: 'journey' },
  widget: { name: 'widget' },
  'plan-move': { name: 'plan-move', workout: planned() },
  'gym-ready': { name: 'gym-ready' },
};

const CONTROLS =
  'button, a[href], input, select, textarea, [role=switch], [role=radio], [role=checkbox], [role=tab], [role=dialog]';
const english = new Set(Object.values(messages.en));
const vietnamese = new Set(Object.values(messages.vi));

const hidden = (element: Element) => element.closest('[aria-hidden=true], [hidden]') !== null;
const visible = (root: Element, selector: string) =>
  [...root.querySelectorAll<HTMLElement>(selector)].filter((element) => !hidden(element));

function check(screen: Element, language: Locale) {
  expect(document.documentElement.lang).toBe(language);
  for (const control of visible(screen, CONTROLS)) expect(control, control.outerHTML).toHaveAccessibleName();
  for (const picture of visible(screen, 'img, svg, [role=img]')) {
    // An empty text says that a picture is decoration.
    if (picture.getAttribute('alt') !== '') expect(picture, picture.outerHTML).toHaveAccessibleName();
  }
  const levels = visible(screen, 'h1, h2, h3, h4').map((heading) => Number(heading.tagName[1]));
  expect(levels[0]).toBe(1);
  expect(levels.filter((level) => level === 1)).toHaveLength(1);
  levels.forEach((level, at) => expect(level - (levels[at - 1] ?? 0)).toBeLessThanOrEqual(1));
  expect([...screen.querySelectorAll<HTMLElement>('[tabindex]')].filter((e) => e.tabIndex > 0)).toEqual([]);
  const words = visible(screen, 'button, label, h1, h2, h3').map((e) => e.textContent?.trim() ?? '');
  const other = language === 'vi' ? [english, vietnamese] : [vietnamese, english];
  expect(words.filter((word) => other[0]?.has(word) && !other[1]?.has(word))).toEqual([]);
}

const current = () => document.querySelector('[data-current]') as HTMLElement;

test.each(
  (['en', 'vi'] as const).flatMap((language) =>
    Object.values(routes).map((route) => [route.name, language, route] as const),
  ),
)('%s has names, headings and the focus (%s)', async (_, language, route) => {
  await open('SIGNED_IN', {
    ...handlers,
    settings_get: () => ({ language: language === 'en' ? 'EN' : 'VI', theme: 'SYSTEM', keepScreenOn: false }),
  });
  useLanguage(language === 'en' ? 'EN' : 'VI');
  await waitFor(() => expect(current().querySelector('h1')).not.toBeNull());
  await router.push(route);
  await waitFor(() => expect(router.screen.route).toBe(route));
  // Everything is read. A screen that needs nothing is ready at once.
  await waitFor(() => expect(current().querySelector('.animate-spin')).toBeNull());
  expect(current().querySelector('[role=alert]')).toBeNull();
  await waitFor(() => expect(document.activeElement).toBe(current().querySelector('h1')));
  check(current(), language);
});

test.each(['SIGNED_OUT', 'NEEDS_PROFILE'] as const)('the first screen has names (%s)', async (state) => {
  await open(state);
  check(current(), 'en');
});

test('a dialog takes the focus and gives it back', async () => {
  await open('SIGNED_IN', handlers);
  await router.push({ name: 'data' });
  const opener = await waitFor(() => {
    const found = [...current().querySelectorAll('button')].at(-1) as HTMLElement;
    expect(found).toHaveTextContent('Delete all fitness records');
    return found;
  });
  opener.focus();
  opener.click();
  const dialog = await waitFor(() => {
    const found = document.querySelector('[role=dialog], dialog');
    expect(found).toHaveAccessibleName('Delete all fitness records?');
    return found as HTMLElement;
  });
  await waitFor(() => expect(dialog.contains(document.activeElement)).toBe(true));
  goBack();
  await waitFor(() => expect(document.activeElement).toBe(opener));
});
