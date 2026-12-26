import { waitFor } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import { today } from '../../lib/dates';
import { duration } from '../../lib/values';
import { answer, closeApp, fail, open, page, tab, tap, title, type } from '../../test/app';
import { detail, planned, planOf } from '../../test/fitness';

afterEach(closeApp);

const HOUR = 3_600_000;
const START = new Date(2027, 0, 4, 18, 0).getTime();
const saved = (changes = {}, quickLog = {}) =>
  detail(
    {
      activityType: 'GYM',
      sessionType: 'QUICK_LOG',
      title: null,
      startedAtMs: START,
      endedAtMs: START + HOUR,
      utcOffsetMinutes: -new Date(START).getTimezoneOffset(),
      activeMs: HOUR,
      distanceM: null,
      ...changes,
    },
    { edit: 'QUICK_LOG', quickLog: { muscles: [], photo: null, ...quickLog } },
  );
const see = (text: string | RegExp) => waitFor(() => expect(page().getByText(text)).toBeInTheDocument());

async function openLog(handlers: Parameters<typeof open>[1] = {}) {
  const app = await open('SIGNED_IN', {
    quick_log_save: () => saved(),
    activity_get: () => saved(),
    ...handlers,
  });
  await tab('Training');
  await tap(/^Log a gym workout/);
  await title('Log a gym workout');
  return app;
}

test('date, start and end are enough, and the length is shown at once', async () => {
  const app = await openLog();
  expect(page().getByLabelText('Date')).toHaveValue(today());
  await see('Enter start and end');
  await type('Date', '2027-01-04');
  await type('Start', '18:00');
  await type('End', '19:15');
  await see('1 h 15 min');
  for (const word of [/Weight/, /Repetition/, /Exercise/]) expect(page().queryByLabelText(word)).toBeNull();
  await tap('Save workout');
  await title('Gym');
  expect(app.asked('quick_log_save')).toEqual([
    {
      id: null,
      startedAtMs: START,
      endedAtMs: START + 1.25 * HOUR,
      utcOffsetMinutes: -new Date(START).getTimezoneOffset(),
      muscles: [],
      notes: null,
      photoDraftId: null,
      removePhoto: false,
      occurrence: null,
    },
  ]);
});

test('an end before the start is on the next day, and the screen says so', async () => {
  const app = await openLog();
  await type('Date', '2027-01-04');
  await type('Start', '23:30');
  await type('End', '00:15');
  await see('45 min');
  await see(/next day, Tuesday, January 5/);
  await tap('Save workout');
  await waitFor(() => expect(app.asked('quick_log_save')).toHaveLength(1));
  expect(app.asked('quick_log_save')).toMatchObject([{ endedAtMs: START + 6.25 * HOUR }]);
});

test('missing and wrong times are named at their field, and nothing is lost', async () => {
  const app = await openLog({ quick_log_save: () => fail('VALIDATION', ['endedAt', 'overHalfDay']) });
  await type('Notes', 'Heavy legs');
  await tap('Save workout');
  await waitFor(() => expect(page().getByLabelText('Start')).toHaveAttribute('aria-invalid', 'true'));
  await type('Start', '06:00');
  await tap('Save workout');
  await waitFor(() => expect(page().getByLabelText('End')).toHaveAttribute('aria-invalid', 'true'));
  expect(app.asked('quick_log_save')).toHaveLength(0);
  await type('End', '19:00');
  await tap('Save workout');
  await see('This is more than 12 hours. Check the start and the end.');
  expect(page().getByLabelText('Notes')).toHaveValue('Heavy legs');
});

test('muscles, a note and a photo can be added', async () => {
  const app = await openLog({
    media_pick: () => ({ draftId: 'd1', width: 400, height: 300, byteSize: 1000 }),
  });
  await type('Start', '18:00');
  await type('End', '19:00');
  page().getByRole('checkbox', { name: 'Legs' }).click();
  page().getByRole('checkbox', { name: 'Back' }).click();
  await type('Notes', ' Good ');
  await tap('Choose photo');
  expect(await page().findByRole('img', { name: 'Photo of this workout' })).toHaveAttribute(
    'src',
    'http://media.localhost/draft/d1',
  );
  await tap('Save workout');
  await title('Gym');
  expect(app.asked('quick_log_save')).toMatchObject([
    { muscles: ['BACK', 'LEGS'], notes: 'Good', photoDraftId: 'd1', removePhoto: false },
  ]);
  // Rust has used the file.
  expect(app.asked('media_discard')).toEqual([]);
});

test('a saved one shows what is known, can be changed, and its photo removed', async () => {
  const photo = { id: 'ph1', width: 400, height: 300 };
  const now = saved({ notes: 'Good' }, { muscles: ['CHEST', 'ARMS'], photo });
  const app = await open('SIGNED_IN', {
    activity_list: () => ({ items: [now.activity], nextCursor: null }),
    activity_get: () => now,
    quick_log_save: () => saved(),
  });
  await tab('Training');
  await tap(/^Gym.*2027/);
  await see('Chest, Arms');
  await see('1 h 0 min');
  expect(page().getByRole('img', { name: 'Photo of this workout' })).toHaveAttribute(
    'src',
    'http://media.localhost/workout/ph1',
  );
  await tap('Change activity');
  await title('Change workout');
  expect(await page().findByLabelText('Start')).toHaveValue('18:00');
  await tap('Remove photo');
  expect(page().queryByRole('img', { name: 'Photo of this workout' })).toBeNull();
  await tap('Save workout');
  await waitFor(() => expect(app.asked('quick_log_save')).toHaveLength(1));
  expect(app.asked('quick_log_save')).toMatchObject([
    { id: 'a1', startedAtMs: START, muscles: ['CHEST', 'ARMS'], notes: 'Good', removePhoto: true },
  ]);
  await title('Gym');
});

test('a planned gym workout is written down with it', async () => {
  const app = await open('SIGNED_IN', {
    plan_get: planOf(planned()),
    quick_log_save: () => saved(),
    activity_get: () => saved(),
  });
  await tab('Training');
  await tap('More about Leg day');
  await answer('Add a record');
  await title('Log a gym workout');
  expect(page().getByLabelText('Start')).toHaveValue('18:00');
  await type('End', '18:40');
  await tap('Save workout');
  await waitFor(() => expect(app.asked('quick_log_save')).toHaveLength(1));
  expect(app.asked('quick_log_save')).toMatchObject([{ occurrence: planned().occurrence }]);
});

test('a length is written in hours and minutes', () => {
  expect([0, 59 * 60_000, HOUR, 90 * 60_000].map(duration)).toEqual([
    '0 min',
    '59 min',
    '1 h 0 min',
    '1 h 30 min',
  ]);
});
