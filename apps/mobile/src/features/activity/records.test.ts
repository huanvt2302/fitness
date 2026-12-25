import { screen } from '@testing-library/svelte';
import { afterEach, expect, test, vi } from 'vitest';

import { today } from '../../lib/dates';
import {
  answer,
  button,
  closeApp,
  dialog,
  fail,
  later,
  open,
  page,
  tab,
  tap,
  title,
  type,
} from '../../test/app';
import { activity, detail, planned, planOf, session } from '../../test/fitness';
import type { ActivityDetail } from '../../lib/ipc';

afterEach(async () => {
  vi.useRealTimers();
  await closeApp();
});

const list = () => ({ items: [activity()], nextCursor: null });

async function openRecord(record: ActivityDetail) {
  const app = await open('SIGNED_IN', {
    activity_list: list,
    activity_get: () => record,
    activity_update: () => record,
    activity_delete: () => null,
  });
  await tab('Activity');
  await tap(/^Morning run/);
  await title((record.activity.title ?? 'Running').trim());
  return app;
}

test('a timer starts, pauses, goes on and is saved with a corrected time', async () => {
  let now: ReturnType<typeof session> | null = null;
  const app = await open('SIGNED_IN', {
    session_current: () => now,
    timer_start: ({ activityType, title: name }) => (now = session({ activityType, title: name })),
    session_pause: () => (now = session({ state: 'PAUSED' })),
    session_resume: () => (now = session()),
    session_finish: () => {
      now = null;
      return detail({ activityType: 'WALKING', title: 'Around the lake' });
    },
    activity_get: () => detail({ activityType: 'WALKING', title: 'Around the lake' }),
  });
  await tab('Activity');
  await tap('Timer');
  await page()
    .findByLabelText('Walking')
    .then((radio) => radio.click());
  await tap('Start timer');
  await title('Walking');
  expect(app.asked('timer_start')).toMatchObject([
    { activityType: 'WALKING', title: null, occurrence: null },
  ]);
  expect(await page().findByRole('timer')).toHaveTextContent('1:05');
  await tap('Pause');
  expect(await page().findByText('Paused')).toBeInTheDocument();
  await tap('Resume');
  await tap('Finish');
  await type('Name', ' Around the lake ');
  await type('Distance (km)', '3,25');
  await tap('Save workout');
  await title('Around the lake');
  expect(app.asked('session_finish')).toEqual([
    { sessionId: 's1', title: 'Around the lake', notes: null, activeMs: null, distanceM: 3250 },
  ]);
});

test('an uncertain time must be checked, and only a change of it is sent', async () => {
  const app = await open('SIGNED_IN', {
    session_current: () => session({ activeMs: 5_400_000, state: 'PAUSED', timeUncertain: true }),
    session_finish: () => fail('VALIDATION', ['activeMs', 'tooShort']),
  });
  await tab('Activity');
  await tap('Continue');
  expect(await page().findByText(/restarted or its clock changed/)).toBeInTheDocument();
  await tap('Finish');
  expect(await page().findByLabelText('Hours')).toHaveValue('1');
  await type('Hours', '0');
  await type('Minutes', '0');
  await type('Notes', 'Kept');
  await tap('Save workout');
  expect(await page().findByText('Enter at least 1 minute.')).toBeInTheDocument();
  expect(page().getByLabelText('Notes')).toHaveValue('Kept');
  expect(app.asked('session_finish')).toMatchObject([{ activeMs: 0 }]);
});

test('discarding asks first', async () => {
  let isOpen = true;
  const app = await open('SIGNED_IN', {
    session_current: () => (isOpen ? session() : null),
    session_discard: () => {
      isOpen = false;
      return null;
    },
  });
  await tab('Activity');
  await tap('Continue');
  await tap('Discard');
  await dialog();
  await answer('Cancel');
  await vi.waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(app.asked('session_discard')).toHaveLength(0);
  await tap('Discard');
  await answer('Discard');
  await title('Activity');
  expect(await button('Timer')).toBeInTheDocument();
});

test('while something is open, nothing else can be started', async () => {
  await open('SIGNED_IN', { session_current: () => session(), plan_get: planOf(planned()) });
  await tab('Activity');
  expect(await page().findByText(/Finish or discard what is open/)).toBeInTheDocument();
  expect(page().queryByRole('button', { name: 'Timer' })).toBeNull();
  expect(page().queryByRole('button', { name: 'Start Leg day' })).toBeNull();
});

test('changing only the notes sends time and distance back exactly', async () => {
  const app = await openRecord(detail());
  await tap('Change activity');
  expect(await page().findByLabelText('Start time')).toHaveValue('07:30');
  expect(page().getByLabelText('Distance (km)')).toHaveValue('5');
  await type('Notes', 'Windy');
  await tap('Save');
  await title('Morning run');
  const { startedAtMs, activeMs, distanceM } = activity();
  expect(app.asked('activity_update')).toMatchObject([
    { id: 'a1', startedAtMs, activeMs, distanceM, utcOffsetMinutes: 420, notes: 'Windy' },
  ]);
});

test('a new start time stays in the time zone of the record', async () => {
  const elsewhere = detail({ utcOffsetMinutes: -300 });
  const app = await openRecord(elsewhere);
  await tap('Change activity');
  await type('Date', '2027-01-02');
  await type('Start time', '06:00');
  await tap('Save');
  await title('Morning run');
  expect(app.asked('activity_update')).toMatchObject([
    { startedAtMs: Date.parse('2027-01-02T06:00:00-05:00'), utcOffsetMinutes: -300 },
  ]);
});

test('of an import only the notes can be changed, and it is not deleted here', async () => {
  const app = await openRecord(
    detail({ source: 'HEALTH_CONNECT', title: ' From a watch ' }, { edit: 'NOTES', canDelete: false }),
  );
  expect(page().queryByRole('button', { name: 'Delete activity' })).toBeNull();
  await tap('Change activity');
  expect(await page().findByLabelText('Notes')).toBeInTheDocument();
  expect(page().queryByLabelText('Name')).toBeNull();
  expect(page().queryByLabelText('Date')).toBeNull();
  await tap('Save');
  await waitForCall(app);
  expect(app.asked('activity_update')).toMatchObject([{ title: ' From a watch ' }]);
});

const waitForCall = (app: Awaited<ReturnType<typeof open>>) =>
  vi.waitFor(() => expect(app.asked('activity_update')).toHaveLength(1));

test('deleting asks first and leaves the screen', async () => {
  const app = await openRecord(detail());
  await tap('Delete activity');
  await answer('Delete activity');
  await title('Activity');
  expect(app.asked('activity_delete')).toEqual([{ id: 'a1' }]);
});

test('a missing distance is not shown as zero', async () => {
  await openRecord(detail({ distanceM: null }));
  expect(await page().findByText('Not available')).toBeInTheDocument();
});

test('a past activity needs a number, and is linked to its plan', async () => {
  const app = await open('SIGNED_IN', {
    plan_get: planOf(planned({ title: 'Easy run', activityType: 'RUNNING' })),
    activity_create: () => activity(),
  });
  await tab('Activity');
  await tap('More about Easy run');
  await answer('Add a record');
  await title('Add a past activity');
  expect(await page().findByLabelText('Minutes')).toHaveValue('45');
  expect(page().getByLabelText('Start time')).toHaveValue('18:00');
  await type('Distance (km)', 'far');
  await tap('Save');
  expect(await page().findByText('Enter a number.')).toBeInTheDocument();
  expect(app.asked('activity_create')).toHaveLength(0);
  await type('Distance (km)', '4.2');
  await tap('Save');
  await title('Activity');
  const startedAtMs = Date.parse(`${today()}T18:00`);
  expect(app.asked('activity_create')).toMatchObject([
    {
      title: 'Easy run',
      startedAtMs,
      endedAtMs: startedAtMs + 2_700_000,
      activeMs: 2_700_000,
      distanceM: 4200,
      occurrence: { scheduleId: 'p1' },
    },
  ]);
});

test('only the newest answer is shown', async () => {
  const slow = later<ReturnType<typeof list>>();
  const app = await open('SIGNED_IN', { activity_list: () => slow.answer });
  await tab('Activity');
  app.replace({ activity_list: list });
  app.tell('PLAN_CHANGED');
  expect(await page().findByRole('button', { name: /Morning run/ })).toBeInTheDocument();
  slow.arrive({ items: [], nextCursor: null });
  await Promise.resolve();
  expect(page().getByRole('button', { name: /Morning run/ })).toBeInTheDocument();
});
