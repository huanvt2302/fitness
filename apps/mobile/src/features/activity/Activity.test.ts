import { screen } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import type { ActiveRun } from '../../lib/ipc';
import { answer, button, closeApp, dialog, fail, open, openLink, page, tab, tap } from '../../test/app';
import { activity } from '../../test/fitness';

afterEach(closeApp);

const run: ActiveRun = {
  sessionId: 'a',
  state: 'RECORDING',
  startedAtMs: 0,
  activeMs: 65_000,
  distanceM: null,
  paceSPerKm: null,
  hasSignal: false,
  gapMs: 0,
  savedPoints: 0,
};

test('without records, every part of the tab says so', async () => {
  await open('SIGNED_IN');
  await tab('Activity');
  expect(await page().findByText('Nothing planned today')).toBeInTheDocument();
  expect(await page().findByText('0 workouts')).toBeInTheDocument();
  expect(await page().findByText('No activities yet')).toBeInTheDocument();
  expect(page().getByText(/stays on this phone/)).toBeInTheDocument();
});

test('one part that cannot be read leaves the others, and can be tried again', async () => {
  const app = await open('SIGNED_IN', { activity_list: () => fail('STORAGE') });
  await tab('Activity');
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
  await tab('Activity');
  expect(await page().findByText('2 workouts')).toBeInTheDocument();
  expect(page().getByText('Time: 1:05:00')).toBeInTheDocument();
  expect(page().getByText('2 of 3 workouts')).toBeInTheDocument();
});

test('a run shows a missing distance as not available, not zero', async () => {
  await open('SIGNED_IN', { run_start: () => run });
  await openLink('Run with GPS (trial)');
  await tap('Start run');
  expect(await page().findByText('1:05')).toBeInTheDocument();
  expect(page().getByText('Not available')).toBeInTheDocument();
  expect(page().getByText('Waiting for GPS')).toBeInTheDocument();
});

test('an interrupted run offers three choices, and asks before it is discarded', async () => {
  const app = await open('SIGNED_IN', {
    run_start: () => ({ ...run, state: 'INTERRUPTED', distanceM: 1500 }),
    run_recover: () => ({ ...run, state: 'COMPLETED' }),
  });
  await openLink('Run with GPS (trial)');
  await tap('Start run');
  expect(await page().findByText('1.50 km')).toBeInTheDocument();
  expect(await button('Continue run')).toBeInTheDocument();
  await tap('Discard run');
  await dialog();
  await answer('Cancel');
  expect(app.asked('run_recover')).toHaveLength(0);
  await tap('Save what was recorded');
  expect(await page().findByRole('button', { name: 'Start run' })).toBeInTheDocument();
  expect(app.asked('run_recover')).toEqual([{ sessionId: 'a', choice: 'SAVE' }]);
});

test('health data is imported only after permission', async () => {
  const app = await open('SIGNED_IN', {
    health_status: () => ({ availability: 'AVAILABLE', granted: [], lastSyncMs: null }),
    health_request_permissions: () => ({
      availability: 'AVAILABLE',
      granted: ['EXERCISE'],
      lastSyncMs: null,
    }),
    health_sync: () => ({ added: 2, updated: 0, removed: 1, unchanged: 0, skipped: 0 }),
  });
  await openLink('Health Connect');
  const choose = await page().findByRole('button', { name: 'Choose permissions' });
  const purposes = page().getAllByText(/^(Exercise|Distance|Heart rate): /);
  expect(purposes).toHaveLength(3);
  for (const purpose of purposes) {
    expect(purpose.compareDocumentPosition(choose)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  }
  expect(page().queryByText(/Steps/)).toBeNull();
  expect(page().queryByRole('button', { name: 'Import exercise' })).toBeNull();
  await tap('Choose permissions');
  expect(app.asked('health_request_permissions')).toEqual([
    { types: ['EXERCISE', 'DISTANCE', 'HEART_RATE'] },
  ]);
  await tap('Import exercise');
  expect(await screen.findByText('Added 2, updated 0, removed 1')).toBeInTheDocument();
});
