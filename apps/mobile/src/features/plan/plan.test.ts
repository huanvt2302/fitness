import { waitFor } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import { addDays, today, weekday } from '../../lib/dates';
import type { ReminderStatus, Schedule } from '../../lib/ipc';
import {
  answer,
  choose,
  closeApp,
  dialog,
  fail,
  open,
  openLink,
  page,
  tab,
  tap,
  title,
  type,
} from '../../test/app';
import { planned, planOf, session, suggestion } from '../../test/fitness';

afterEach(closeApp);

const schedule: Schedule = {
  id: 'p1',
  title: 'Leg day',
  activityType: 'GYM',
  routineId: null,
  isRestDay: false,
  startDate: '2026-01-05',
  endDate: null,
  localTime: '18:00',
  weekdays: [1, 4],
  plannedMinutes: 45,
  reminderMinutesBefore: 30,
};
const reminders = (changes: Partial<ReminderStatus> = {}): ReminderStatus => ({
  settings: { enabled: true, quietFrom: null, quietUntil: null },
  allowed: true,
  backgroundRestricted: false,
  nextAtMs: null,
  ...changes,
});

test('a planned gym workout starts with its routine and its plan', async () => {
  let isOpen = false;
  const app = await open('SIGNED_IN', {
    plan_get: planOf(planned()),
    session_current: () => (isOpen ? session({ title: 'Leg day' }) : null),
    gym_suggest: ({ occurrence }) => {
      const [first] = suggestion().workouts;
      if (!first) throw new Error('no workout');
      const workouts = [{ ...first, routineId: 'r1', name: 'Legs', kind: null }];
      return suggestion({ occurrence, title: 'Leg day', program: null, workouts });
    },
    gym_start: () => {
      isOpen = true;
      return session({ title: 'Leg day' });
    },
  });
  await tab('Training');
  await tap('Start Leg day');
  await title('Leg day');
  expect(await page().findByText('From your plan')).toBeInTheDocument();
  expect(app.asked('gym_start')).toHaveLength(0);
  await tap('Start workout');
  await waitFor(() => expect(page().queryByText('From your plan')).toBeNull());
  expect(app.asked('gym_start')).toMatchObject([
    { routineId: 'r1', occurrence: { scheduleId: 'p1', originalDate: today() } },
  ]);
});

test('a workout can be marked as done, and that can be undone', async () => {
  const app = await open('SIGNED_IN', { plan_get: planOf(planned()) });
  await tab('Training');
  await page().findByText('Planned');
  app.replace({ plan_get: planOf(planned({ status: 'DONE' })) });
  await tap('Mark Leg day as done');
  await waitFor(() => expect(page().queryByText('Planned')).toBeNull());
  await tap('More about Leg day');
  await answer('Undo');
  await waitFor(() => expect(app.asked('occurrence_change')).toHaveLength(2));
  expect(app.asked('occurrence_change')).toMatchObject([{ action: 'DONE' }, { action: 'RESTORE' }]);
});

test('with a linked record there is only the way to it', async () => {
  await open('SIGNED_IN', { plan_get: planOf(planned({ status: 'DONE', sessionId: 'a1' })) });
  await tab('Training');
  expect(await page().findByRole('button', { name: 'Open the record' })).toBeInTheDocument();
  expect(page().queryByRole('button', { name: /Leg day/ })).toBeNull();
});

test('a refused change is explained beside the workout', async () => {
  await open('SIGNED_IN', {
    plan_get: planOf(planned()),
    occurrence_change: () => fail('CONFLICT', ['occurrence', 'done']),
  });
  await tab('Training');
  await tap('More about Leg day');
  await answer('Skip');
  expect(await page().findByText('This workout is already done or in progress.')).toBeInTheDocument();
});

test('a workout is moved to another day', async () => {
  const app = await open('SIGNED_IN', { plan_get: planOf(planned()) });
  await tab('Training');
  await tap('More about Leg day');
  await answer('Move');
  await title('Move workout');
  await type('Time', '07:15');
  await tap('Move');
  await title('Training');
  expect(app.asked('occurrence_change')).toMatchObject([
    { action: 'MOVE', newDate: addDays(today(), 1), newTime: '07:15' },
  ]);
});

const other = { occurrence: { scheduleId: 'p2', originalDate: today() } };

test('the month says in words what each day holds', async () => {
  await open('SIGNED_IN', {
    plan_get: ({ fromDate, toDate }) => {
      const days = [];
      for (let date = fromDate; date <= toDate; date = addDays(date, 1)) {
        const workouts =
          date === today() ? [planned(), planned({ ...other, status: 'DONE', title: 'Run' })] : [];
        days.push({ date, restScheduleId: null, workouts });
      }
      return { today: today(), days };
    },
  });
  await openLink('Plan');
  // The week names only the days with something on them.
  expect(await page().findByText('Leg day')).toBeInTheDocument();
  expect(page().queryByText('Nothing planned')).toBeNull();
  await tap('Next');
  expect(await page().findByText('Nothing planned in this week')).toBeInTheDocument();
  await tap('Today');
  await tap('Month');
  const day = await page().findByRole('button', { name: /Today, 1 planned, 1 done$/ });
  expect(day).toHaveAttribute('aria-pressed', 'true');
  expect(page().getAllByRole('button', { name: /Nothing planned$/ }).length % 7).toBe(6);
  await tap('Next');
  await tap('Today');
  expect(await page().findByText('Leg day')).toBeInTheDocument();
});

test('a weekly plan with a reminder asks for notifications after it is saved', async () => {
  const app = await open('SIGNED_IN', {
    schedule_save: () => schedule,
    reminder_status: () => reminders({ allowed: false }),
    reminder_ask_permission: () => reminders({ allowed: false }),
  });
  await openLink('Plan');
  await tap('Plan a workout');
  await title('New plan');
  await type('Name', ' Leg day ');
  await choose('Reminder', '30');
  await page()
    .findByLabelText('Every week')
    .then((radio) => radio.click());
  await tap('Save');
  expect((await dialog()).getByText(/locked screen does not show/)).toBeInTheDocument();
  expect(app.asked('schedule_save')).toEqual([
    {
      id: null,
      title: 'Leg day',
      activityType: 'GYM',
      routineId: null,
      isRestDay: false,
      startDate: today(),
      endDate: null,
      localTime: '18:00',
      weekdays: [weekday(today())],
      plannedMinutes: null,
      reminderMinutesBefore: 30,
    },
  ]);
  await answer('Continue');
  await waitFor(() => expect(app.asked('reminder_ask_permission')).toHaveLength(1));
  await title('Plan');
});

test('a repeating plan that has begun changes from today', async () => {
  const app = await open('SIGNED_IN', {
    plan_get: planOf(planned()),
    schedule_get: () => schedule,
    schedule_save: () => fail('VALIDATION', ['endDate', 'outOfRange']),
    schedule_end: () => null,
  });
  await tab('Training');
  await tap('More about Leg day');
  await answer('Change the plan');
  await title('Change plan');
  expect(await page().findByLabelText('Start')).toHaveValue(today());
  expect(page().getByText(/Changes apply from today/)).toBeInTheDocument();
  await type('Last day', '2026-01-06');
  await tap('Save');
  expect(await page().findByText('The end is too early.')).toBeInTheDocument();
  expect(page().getByLabelText('Last day')).toHaveValue('2026-01-06');
  await tap('End this plan');
  await answer('End this plan');
  await title('Training');
  expect(app.asked('schedule_end')).toEqual([{ id: 'p1' }]);
});

test('without a day of the week nothing is saved', async () => {
  const app = await open('SIGNED_IN', { schedule_get: () => schedule });
  await openLink('Plan');
  await tap('Plan a rest day');
  await title('New rest day');
  await page()
    .findByLabelText('Every week')
    .then((radio) => radio.click());
  for (const box of await page().findAllByRole('checkbox', { checked: true })) box.click();
  await tap('Save');
  expect(await page().findByText('Choose at least one day.')).toBeInTheDocument();
  expect(app.asked('schedule_save')).toHaveLength(0);
});

test('reminders say when they cannot appear, and lead to the phone settings', async () => {
  const app = await open('SIGNED_IN', {
    reminder_status: () => reminders({ allowed: false }),
    reminder_update: (settings) =>
      settings.quietFrom === settings.quietUntil
        ? fail('VALIDATION', ['quietHours', 'invalid'])
        : reminders({ settings }),
  });
  await openLink('Reminders');
  await tap('Open phone settings');
  expect(app.asked('phone_page_open')).toEqual([{ page: 'NOTIFICATIONS' }]);
  await page()
    .findByLabelText('Do not remind me at night')
    .then((box) => box.click());
  await type('Until', '22:00');
  await tap('Save');
  expect(await page().findByText('Choose two different times.')).toBeInTheDocument();
  await type('Until', '06:00');
  await tap('Save');
  await waitFor(() => expect(page().queryByText('Choose two different times.')).toBeNull());
  expect(app.asked('reminder_update').at(-1)).toEqual({
    enabled: true,
    quietFrom: '22:00',
    quietUntil: '06:00',
  });
});
