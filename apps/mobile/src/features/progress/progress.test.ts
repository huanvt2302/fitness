import { waitFor } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import type { Analytics, Goals } from '../../lib/ipc';
import { answer, closeApp, fail, open, openLink, page, tap, type } from '../../test/app';
import { bench } from '../../test/fitness';

afterEach(closeApp);

const analytics: Analytics = {
  periods: [
    {
      fromDate: '2026-12-28',
      toDate: '2027-01-03',
      workouts: 0,
      activeMs: 0,
      distanceM: null,
      withoutDistance: 0,
    },
    {
      fromDate: '2027-01-04',
      toDate: '2027-01-10',
      workouts: 2,
      activeMs: 5_400_000,
      distanceM: 7_500,
      withoutDistance: 1,
    },
  ],
  types: [{ activityType: 'RUNNING', workouts: 2, activeMs: 5_400_000, distanceM: 7_500 }],
  weeksInARow: 1,
  bestWeeksInARow: 4,
  records: [{ kind: 'FASTEST_RUN', sessionId: 'a1', date: '2027-01-05', value: 330 }],
  strength: [
    {
      exercise: bench,
      heaviest: { sessionId: 'x', date: '2027-01-04', reps: 5, weightG: 80_000 },
      mostReps: null,
    },
  ],
};

test('without an activity there are no empty charts', async () => {
  await open('SIGNED_IN');
  await openLink('Progress');
  expect(await page().findByText(/appears here after the first activity/)).toBeInTheDocument();
  expect(page().queryByRole('img')).toBeNull();
});

test('charts tell a missing distance from zero', async () => {
  const app = await open('SIGNED_IN', { analytics_get: () => analytics });
  await openLink('Progress');
  const [workouts, , distance] = await page().findAllByRole('img');
  expect(workouts?.querySelectorAll('rect')).toHaveLength(2);
  expect(distance?.querySelectorAll('rect')).toHaveLength(1);
  expect(distance).toHaveAccessibleName('Distance (km). Jan 4 – Jan 10: 7.5 km. Highest: 7.5 km.');
  expect(page().getByText('1 activities have no distance and are not in this sum.')).toBeInTheDocument();
  expect(page().getByText('Now: 1. Longest: 4.')).toBeInTheDocument();
  expect(page().getByRole('button', { name: /Fastest average pace.*5:30 \/km/ })).toBeInTheDocument();
  expect(page().getByRole('button', { name: /Barbell bench press.*5 × 80 kg/ })).toBeInTheDocument();
  await tap('Months');
  await waitFor(() => expect(app.asked('analytics_get').at(-1)).toEqual({ period: 'MONTH' }));
});

const week = (value: number, paused = false) => ({
  weekStart: '2027-01-04',
  value,
  withoutDistance: 0,
  target: 10_000,
  paused,
  reached: value >= 10_000,
});
const goals: Goals = {
  today: '2027-01-05',
  goals: [{ kind: 'WEEKLY_RUN_DISTANCE', target: 10_000, paused: false, weeks: [week(3_500)] }],
  habits: [
    {
      id: 'h1',
      name: 'Stretch',
      daysPerWeek: 4,
      checkedDates: ['2027-01-04'],
      weeks: [{ weekStart: '2027-01-04', days: 1 }],
    },
  ],
};

test('a goal in kilometres is sent in metres, and can be paused and ended', async () => {
  const app = await open('SIGNED_IN', { goal_list: () => goals });
  await openLink('Goals and habits');
  expect(await page().findByText('3.5 of 10 km')).toBeInTheDocument();
  expect(page().getByText(/Goal: 10 km/)).toBeInTheDocument();
  const field = page()
    .getAllByLabelText('Goal')
    .find((input) => (input as HTMLInputElement).value === '10') as HTMLInputElement;
  field.value = '12,5';
  field.dispatchEvent(new Event('input', { bubbles: true }));
  await tap('Save');
  await waitFor(() => expect(app.asked('goal_save')).toHaveLength(1));
  await tap('Pause');
  await waitFor(() => expect(app.asked('goal_save')).toHaveLength(2));
  expect(app.asked('goal_save')).toEqual([
    { kind: 'WEEKLY_RUN_DISTANCE', target: 12_500, paused: false },
    { kind: 'WEEKLY_RUN_DISTANCE', target: 10_000, paused: true },
  ]);
  await tap('End goal');
  await answer('End goal');
  await waitFor(() => expect(app.asked('goal_end')).toEqual([{ kind: 'WEEKLY_RUN_DISTANCE' }]));
});

test('a habit is ticked for one of the last seven days', async () => {
  const app = await open('SIGNED_IN', { goal_list: () => goals });
  await openLink('Goals and habits');
  expect(await page().findByText('1 of 4 days this week')).toBeInTheDocument();
  expect(page().getByRole('button', { name: 'Monday, January 4' })).toHaveAttribute('aria-pressed', 'true');
  await tap('Tuesday, January 5');
  expect(app.asked('habit_check')).toEqual([{ id: 'h1', date: '2027-01-05', done: true }]);
});

test('too many habits are explained and the name stays', async () => {
  await open('SIGNED_IN', {
    goal_list: () => ({ ...goals, goals: [] }),
    habit_save: () => fail('VALIDATION', ['habits', 'limit']),
  });
  await openLink('Goals and habits');
  await tap('New habit');
  await type('Name', 'Walk');
  await tap('Save');
  expect(
    await page().findByText('There would be more than 20 habits. Archive some first.'),
  ).toBeInTheDocument();
  expect(page().getByLabelText('Name')).toHaveValue('Walk');
});
