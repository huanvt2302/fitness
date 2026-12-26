import { screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, expect, test, vi } from 'vitest';

import type { ActiveRun, RunCheck, RunDetail, RunRoute } from '../../lib/ipc';
import { useLanguage } from '../../lib/i18n';
import {
  answer,
  button,
  closeApp,
  dialog,
  fail,
  goBack,
  open,
  openLink,
  page,
  tab,
  tap,
  title,
} from '../../test/app';
import { activity, detail, planned, planOf } from '../../test/fitness';

afterEach(async () => {
  vi.useRealTimers();
  await closeApp();
});

const active = (changes: Partial<ActiveRun> = {}): ActiveRun => ({
  sessionId: 'a',
  state: 'RECORDING',
  startedAtMs: 0,
  activeMs: 65_000,
  distanceM: null,
  paceSPerKm: null,
  currentPaceSPerKm: null,
  hasSignal: true,
  gapMs: 0,
  noSignalMs: 0,
  lastSplit: null,
  savedPoints: 0,
  ...changes,
});
const check = (changes: Partial<RunCheck> = {}): RunCheck => ({
  problem: null,
  asksPermission: false,
  warnings: [],
  maker: 'OTHER',
  ...changes,
});
const recorded: RunDetail = {
  gapMs: 0,
  noSignalMs: 130_000,
  splits: [
    { position: 1, distanceM: 1000, activeMs: 330_000, paceSPerKm: 330, hasGap: false },
    { position: 2, distanceM: 420, activeMs: 150_000, paceSPerKm: null, hasGap: true },
  ],
  routeDeleted: false,
};
const line: [number, number][] = [
  [100, 100],
  [900, 900],
];
const drawing = (whole: boolean): RunRoute => ({
  state: 'AVAILABLE',
  shape: { lines: [line], start: whole ? [100, 100] : null, end: whole ? [900, 900] : null },
});
const finished = {
  activity_get: () => detail({ source: 'GPS', activityType: 'RUNNING' }),
  run_get: () => recorded,
  run_route: ({ whole }: { whole: boolean }) => drawing(whole),
};

async function openStart() {
  await tab('Training');
  await tap('Start run');
  await title('Run');
}

test('a run is started, and values that are not known are not shown as zero', async () => {
  const app = await open('SIGNED_IN', { run_start: () => active({ hasSignal: false }) });
  await openStart();
  await tap('Start run');
  expect(await page().findByText('Recording')).toBeInTheDocument();
  expect(page().getByRole('timer')).toHaveTextContent('1:05');
  expect(page().getAllByText('Not available')).toHaveLength(3);
  expect(page().getByText('Waiting for GPS. Time goes on, distance does not.')).toBeInTheDocument();
  expect(app.asked('run_start')).toEqual([{ utcOffsetMinutes: expect.any(Number), occurrence: null }]);
});

test('the time runs on between two answers, but not for ever', async () => {
  vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval', 'performance'] });
  const app = await open('SIGNED_IN');
  await tab('Training');
  await tap('Start run');
  app.tellRun(active());
  await page().findByText('Recording');
  vi.advanceTimersByTime(5_000);
  await waitFor(() => expect(page().getByRole('timer')).toHaveTextContent('1:10'));
  vi.advanceTimersByTime(60_000);
  await waitFor(() => expect(page().getByRole('timer')).toHaveTextContent('1:20'));
  app.tellRun(active({ state: 'PAUSED' }));
  await page().findByText('Paused');
  vi.advanceTimersByTime(5_000);
  await waitFor(() => expect(page().getByRole('timer')).toHaveTextContent('1:05'));
});

test('a phone without GPS offers to add the run by hand', async () => {
  await open('SIGNED_IN', { run_check: () => check({ problem: 'NO_GPS' }) });
  await openStart();
  expect(await button('Add a run by hand')).toBeInTheDocument();
  expect(page().queryByRole('button', { name: 'Start run' })).toBeNull();
});

test('a run waits until location is on', async () => {
  const app = await open('SIGNED_IN', { run_check: () => check({ problem: 'LOCATION_OFF' }) });
  await openStart();
  await tap('Open location settings');
  await waitFor(() => expect(app.asked('phone_page_open')).toEqual([{ page: 'LOCATION' }]));
  app.replace({ run_check: () => check() });
  // The same happens when the person comes back from the settings.
  document.dispatchEvent(new Event('visibilitychange'));
  expect(await button('Start run')).toBeInTheDocument();
});

test('the reason for the permission and what can stop a run are said before the start', async () => {
  await open('SIGNED_IN', {
    run_check: () => check({ asksPermission: true, warnings: ['SCREEN_OFF_STOPS_GPS', 'NOTIFICATIONS_OFF'] }),
  });
  await openStart();
  expect(await page().findByText(/needs the precise location/)).toBeInTheDocument();
  expect(page().getByText(/Battery saver is on/)).toBeInTheDocument();
  expect(page().getByText(/Notifications are off/)).toBeInTheDocument();
  expect(await button('Start run')).toBeEnabled();
});

test('a blocked permission leads to the settings of the app', async () => {
  const app = await open('SIGNED_IN', {
    run_start: () => fail('PERMISSION_DENIED', ['location', 'blocked']),
  });
  await openStart();
  await tap('Start run');
  expect(await page().findByText(/Allow the location in the app settings/)).toBeInTheDocument();
  await tap('Open app settings');
  await waitFor(() => expect(app.asked('phone_page_open')).toEqual([{ page: 'APP' }]));
});

test('a lost signal says when location was switched off', async () => {
  const app = await open('SIGNED_IN', { run_check: () => check({ problem: 'LOCATION_OFF' }) });
  await openStart();
  app.tellRun(active({ hasSignal: false }));
  expect(await button('Open location settings')).toBeInTheDocument();
  app.tellRun(active());
  await waitFor(() => expect(page().queryByText('Location is switched off on this phone.')).toBeNull());
});

test('a finished run opens in place of the recording', async () => {
  const app = await open('SIGNED_IN', {
    ...finished,
    run_finish: () => active({ state: 'COMPLETED' }),
  });
  await openStart();
  app.tellRun(active({ distanceM: 1500, paceSPerKm: 330, currentPaceSPerKm: 320 }));
  expect(await page().findByText('1.50 km')).toBeInTheDocument();
  expect(page().getByText('5:20 /km')).toBeInTheDocument();
  await tap('Finish');
  await answer('Save run');
  await title('Morning run');
  expect(await page().findByText('Kilometres')).toBeInTheDocument();
  expect(app.asked('run_finish')).toEqual([{ sessionId: 'a' }]);
  goBack();
  await title('Training');
});

test('a run that was finished from the notification opens too, but not one from before', async () => {
  const app = await open('SIGNED_IN', finished);
  await openStart();
  app.tellRun(active({ sessionId: 'old', state: 'COMPLETED' }));
  expect(await button('Start run')).toBeInTheDocument();
  app.tellRun(active());
  await page().findByText('Recording');
  app.tellRun(active({ state: 'COMPLETED' }));
  await title('Morning run');
  expect(await page().findByText('Kilometres')).toBeInTheDocument();
});

test('discarding asks once more', async () => {
  const app = await open('SIGNED_IN', { run_discard: () => active({ state: 'DISCARDED' }) });
  await openStart();
  app.tellRun(active());
  await tap('Finish');
  await answer('Discard run');
  await waitFor(async () => (await dialog()).getByText('Discard this run?'));
  expect(app.asked('run_discard')).toHaveLength(0);
  await answer('Discard run');
  expect(await button('Start run')).toBeInTheDocument();
  expect(app.asked('run_discard')).toEqual([{ sessionId: 'a' }]);
});

test('an interrupted run can be continued, saved or discarded', async () => {
  const app = await open('SIGNED_IN', { run_resume: () => active() });
  await openStart();
  app.tellRun(active({ state: 'INTERRUPTED' }));
  expect(await page().findByText(/The phone stopped the app/)).toBeInTheDocument();
  expect(await button('Save what was recorded')).toBeInTheDocument();
  expect(await button('Discard run')).toBeInTheDocument();
  await tap('Continue run');
  expect(await page().findByText('Recording')).toBeInTheDocument();
  expect(app.asked('run_resume')).toEqual([{ sessionId: 'a' }]);
});

test('the bar leads to the open run from the other tabs, and is not beside the run', async () => {
  const app = await open('SIGNED_IN');
  await tab('Profile');
  app.tellRun(active({ distanceM: 2345 }));
  const bar = await screen.findByRole('button', { name: /Recording.*2\.3[45] km.*Continue/ });
  bar.click();
  await title('Run');
  await waitFor(() => expect(screen.queryByRole('button', { name: /Recording/ })).toBeNull());
  app.tellRun(null);
  goBack();
  await waitFor(() => expect(screen.queryByRole('button', { name: /Recording/ })).toBeNull());
});

test('an open run can be saved after signing out', async () => {
  const app = await open('SIGNED_OUT', { run_finish: () => active({ state: 'COMPLETED' }) });
  app.tellRun(active({ state: 'INTERRUPTED' }));
  (await screen.findByRole('button', { name: /Your run was interrupted/ })).click();
  await title('Run');
  await tap('Save what was recorded');
  await waitFor(() => expect(page().getByRole('heading', { level: 1 })).toHaveTextContent('FitnessCircle'));
  expect(app.asked('activity_get')).toHaveLength(0);
});

test('a planned run starts with its plan', async () => {
  const workout = planned({ activityType: 'RUNNING', title: 'Easy run' });
  const app = await open('SIGNED_IN', { plan_get: planOf(workout), run_start: () => active() });
  await tab('Training');
  await tap('Start Easy run');
  await title('Run');
  await tap('Start run');
  await page().findByText('Recording');
  expect(app.asked('run_start')).toEqual([
    { utcOffsetMinutes: expect.any(Number), occurrence: workout.occurrence },
  ]);
});

test('runs are listed, and one opens', async () => {
  const app = await open('SIGNED_IN', {
    ...finished,
    run_list: () => ({
      items: [
        {
          sessionId: 'a',
          title: 'Morning run',
          startedAtMs: 1_800_000_000_000,
          endedAtMs: 1_800_001_800_000,
          utcOffsetMinutes: 420,
          activeMs: 1_800_000,
          distanceM: 5000,
          paceSPerKm: 360,
          counted: false,
        },
      ],
      nextCursor: null,
    }),
  });
  await openLink('Run history');
  await tap(/Morning run.*5\.00 km · 30:00.*6:00 \/km.*Not counted/);
  expect(await page().findByText('Kilometres')).toBeInTheDocument();
  expect(app.asked('run_get')).toEqual([{ sessionId: 'a' }]);
});

async function openRecorded(handlers = {}) {
  const app = await open('SIGNED_IN', {
    ...finished,
    activity_list: () => ({ items: [activity({ source: 'GPS' })], nextCursor: null }),
    ...handlers,
  });
  await tab('Training');
  await tap(/Jan/);
  await page().findByText('Kilometres');
  return app;
}

test('a finished run tells its kilometres and what was missing', async () => {
  await openRecorded();
  expect(page().getByText(/GPS was missing for 2:10/)).toBeInTheDocument();
  expect(page().queryByText(/Nothing was recorded/)).toBeNull();
  const rows = within(page().getByRole('table')).getAllByRole('row');
  expect(rows[1]).toHaveTextContent(/1\s*5:30\s*5:30 \/km/);
  expect(rows[2]).toHaveTextContent(/0\.42\s*2:30\s*Not available.*GPS or recording was missing/);
});

test('the route begins without its ends, and says when they are shown', async () => {
  const app = await openRecorded();
  await page().findByRole('img', { name: 'Shape of your route, without a map' });
  expect(app.asked('run_route').at(-1)).toMatchObject({ whole: false });
  await tap('Show whole route');
  expect(await page().findByText(/This shows where you started and ended/)).toBeInTheDocument();
  await tap('Hide route');
  await waitFor(() => expect(page().queryByRole('img')).toBeNull());
  await tap('Show route');
  expect(await page().findByText(/within 200 m/)).toBeInTheDocument();
  expect(page().queryByText(/This shows where you started/)).toBeNull();
});

test('a route is deleted after a question, and the rest stays', async () => {
  const app = await openRecorded();
  await tap('Delete route');
  app.replace({
    run_get: () => ({ ...recorded, routeDeleted: true }),
    run_route: () => ({ state: 'DELETED', shape: null }),
  });
  await answer('Delete route');
  expect(await page().findByText('You deleted the route of this run.')).toBeInTheDocument();
  expect(app.asked('run_delete_route')).toEqual([{ sessionId: 'a1' }]);
  await waitFor(() => expect(page().queryByRole('button', { name: 'Delete route' })).toBeNull());
  expect(page().getByText('Kilometres')).toBeInTheDocument();
});

test('the battery help shows this phone first', async () => {
  await open('SIGNED_IN', { run_check: () => check({ maker: 'OPPO' }) });
  await openStart();
  await tap('If recording stops when the screen is off');
  await title('If recording stops when the screen is off');
  expect(await page().findByText(/Battery usage: allow background/)).toBeVisible();
  expect(page().queryByText('OPPO, realme, OnePlus')).toBeNull();
  expect(page().getByText('Samsung')).toBeInTheDocument();
});

test('the screens are in Vietnamese too', async () => {
  const app = await open('SIGNED_IN');
  await tab('Profile');
  useLanguage('VI');
  app.tellRun(active({ distanceM: 2000 }));
  expect(await screen.findByRole('button', { name: /Đang ghi.*2,00 km/ })).toBeInTheDocument();
});
