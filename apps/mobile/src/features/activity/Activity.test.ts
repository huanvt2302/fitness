import { afterEach, expect, test } from 'vitest';

import { waitFor } from '@testing-library/svelte';
import { closeApp, fail, open, page, tab, tap } from '../../test/app';
import { activity } from '../../test/fitness';

afterEach(closeApp);

test('without records, every part of the tab says so', async () => {
  const app = await open('SIGNED_IN');
  await tab('Training');
  expect(await page().findByText('Nothing planned today')).toBeInTheDocument();
  expect(await page().findByText('0 workouts')).toBeInTheDocument();
  // Nothing to list, so there is no empty list either.
  await waitFor(() => expect(app.asked('activity_list')).toHaveLength(1));
  expect(page().queryByText('Recent activities')).toBeNull();
});

test('one part that cannot be read leaves the others, and can be tried again', async () => {
  const app = await open('SIGNED_IN', { activity_list: () => fail('STORAGE') });
  await tab('Training');
  expect(await page().findByRole('alert')).toHaveTextContent(/could not save or read/);
  expect(page().getByText('Nothing planned today')).toBeInTheDocument();
  app.replace({ activity_list: () => ({ items: [activity()], nextCursor: null }) });
  await tap('Try again');
  // The time where the activity was, not where the phone is now.
  expect(await page().findByRole('button', { name: /Morning run.*Jan 4, 2027, 7:30/ })).toBeInTheDocument();
});

test('the week shows totals and goals', async () => {
  const week = { fromDate: '2027-01-04', toDate: '2027-01-10', distanceM: null, withoutDistance: 0 };
  await open('SIGNED_IN', {
    analytics_get: () => ({
      periods: [{ ...week, workouts: 2, activeMs: 3_900_000 }],
      types: [],
      weeksInARow: 1,
      bestWeeksInARow: 1,
      records: [],
      strength: [],
    }),
    goal_list: () => ({
      today: '2027-01-05',
      habits: [],
      goals: [
        {
          kind: 'WEEKLY_WORKOUTS',
          target: 3,
          paused: false,
          weeks: [
            {
              weekStart: '2027-01-04',
              value: 2,
              withoutDistance: 0,
              target: 3,
              paused: false,
              reached: false,
            },
          ],
        },
      ],
    }),
  });
  await tab('Training');
  expect(await page().findByText('2 workouts')).toBeInTheDocument();
  expect(page().getByText('Time: 1:05:00')).toBeInTheDocument();
  expect(page().getByText('2 of 3 workouts')).toBeInTheDocument();
});
