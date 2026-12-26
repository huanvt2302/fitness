import { fireEvent, waitFor } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import { answer, closeApp, fail, open, page, tab, tap, title, type } from '../../test/app';
import { bench, gym, personalView, personalProfile, session, squat } from '../../test/fitness';

afterEach(closeApp);

const target = (exerciseId: string) => ({ exerciseId, targetSets: 3, targetReps: 10, restSeconds: 90 });

async function openReady(handlers: Parameters<typeof open>[1] = {}) {
  let isOpen = false;
  const app = await open('SIGNED_IN', {
    session_current: () => (isOpen ? session({ source: 'GYM', activityType: 'GYM', gym: gym() }) : null),
    gym_start: () => {
      isOpen = true;
      return session();
    },
    exercise_list: () => [bench, squat],
    ...handlers,
  });
  await tab('Training');
  await tap('Gym workout');
  await title('Whole body A');
  return app;
}

test('a day without a plan shows a whole workout, and two taps start it', async () => {
  const app = await open('SIGNED_IN');
  await tab('Training');
  expect(await page().findByText('2 exercises: Barbell squat, Barbell bench press')).toBeInTheDocument();
  await tap('See and start');
  await title('Whole body A');
  expect(await page().findByText('Made for your values')).toBeInTheDocument();
  expect(page().getByText(/Beginner · .*Muscle.* · .*BMI 22.4/i)).toBeInTheDocument();
  expect(page().getByRole('button', { name: /Barbell squat.*3 × 10.*40 kg/ })).toBeInTheDocument();
  expect(app.asked('gym_start')).toHaveLength(0);
  await tap('Start workout');
  await waitFor(() => expect(app.asked('gym_start')).toHaveLength(1));
  expect(app.asked('gym_start')).toMatchObject([
    {
      routineId: null,
      occurrence: null,
      title: 'Whole body A',
      sessionType: 'GUIDED_WORKOUT',
      exercises: [target('squat'), target('bench')],
    },
  ]);
});

test('everything can be changed before the start', async () => {
  const app = await openReady();
  await tap(/^Barbell squat/);
  await type('Sets', '5');
  await tap('Remove Barbell squat');
  expect(page().getByText('1 exercise')).toBeInTheDocument();
  await tap(/^Barbell bench press/);
  await type('Repetitions for each set', '12');
  await tap('Exchange Barbell bench press');
  await title('Choose an exercise');
  await tap(/Barbell squat/);
  await title('Whole body A');
  await tap('Add exercise');
  await tap(/Barbell bench press/);
  await title('Whole body A');
  expect(await page().findByText('2 exercises')).toBeInTheDocument();
  await tap('Move Barbell bench press, 2 of 2');
  await answer('Move up');
  await waitFor(() =>
    expect(page().getByRole('button', { name: 'Move Barbell bench press, 1 of 2' })).toBeInTheDocument(),
  );
  await tap('Start workout');
  await title('Gym');
  expect(app.asked('gym_start')).toMatchObject([
    { exercises: [target('bench'), { ...target('squat'), targetReps: 12 }] },
  ]);
});

test('weights and repetitions can still be recorded, and the screen can be kept on', async () => {
  const app = await openReady();
  await fireEvent.click(await page().findByRole('switch', { name: 'Keep screen on' }));
  await waitFor(() => expect(page().getByRole('switch', { name: 'Keep screen on' })).toBeChecked());
  expect(app.asked('settings_update')).toMatchObject([{ keepScreenOn: true }]);
  await tap('Record weights and repetitions');
  await title('Gym');
  expect(app.asked('gym_start')).toMatchObject([
    { sessionType: null, exercises: [target('squat'), target('bench')] },
  ]);
});

test('another workout can be chosen, and none too', async () => {
  const app = await openReady();
  await tap('Another workout');
  await answer(/Upper body/);
  await waitFor(() => expect(page().getByText('1 exercise')).toBeInTheDocument());
  await tap('Start without exercises');
  await title('Gym');
  expect(app.asked('gym_start')).toMatchObject([{ exercises: [], title: 'Upper body', sessionType: null }]);
});

test('a wrong number opens its exercise and nothing is lost', async () => {
  await openReady({ gym_start: () => fail('VALIDATION', ['targetSets', 'outOfRange']) });
  await tap(/^Barbell squat/);
  await type('Sets', '40');
  await tap(/^Barbell squat/);
  await tap('Start workout');
  expect(await page().findByText('This is outside of what is possible here.')).toBeInTheDocument();
  expect(page().getByLabelText('Sets')).toHaveValue('40');
});

test('missing values are named, and the way to them is short', async () => {
  const profile = personalProfile({ heightCm: null, equipment: null });
  await openReady({
    personal_get: () => personalView({ profile, bmi: null, missing: ['BODY', 'EQUIPMENT', 'SCHEDULE'] }),
  });
  expect(await page().findByText(/Not entered yet: Your body, Equipment and minutes\./)).toBeInTheDocument();
  await tap('Enter them now');
  await title('About your body');
});

test('an open workout without exercises can be filled', async () => {
  let now = gym();
  const app = await open('SIGNED_IN', {
    session_current: () => session({ source: 'GYM', activityType: 'GYM', gym: now }),
    gym_exercise_add: () => (now = gym()),
  });
  await tab('Training');
  await tap('Continue');
  await tap('Add the suggested exercises');
  await waitFor(() =>
    expect(app.asked('gym_exercise_add')).toEqual([
      { sessionId: 's1', exercises: [target('squat'), target('bench')] },
    ]),
  );
});

test('someone who only runs is not sent to the gym', async () => {
  const profile = personalProfile({ activities: ['RUNNING'] });
  await open('SIGNED_IN', { personal_get: () => personalView({ profile }) });
  await tab('Training');
  expect(await page().findByText('Nothing planned today')).toBeInTheDocument();
  await waitFor(() => expect(page().queryByText('Suggested for you')).toBeNull());
});

test('the three lines in front of an exercise change the order', async () => {
  const app = await openReady();
  const handle = (name: string) => page().getByRole('button', { name: new RegExp(`^Move ${name}`) });
  const items = page().getAllByRole('listitem');
  items.forEach((item, i) => {
    item.getBoundingClientRect = () => new DOMRect(0, 200 + i * 60, 300, 60);
  });
  const pull = async (name: string, by: number, last: 'pointerUp' | 'pointerCancel' = 'pointerUp') => {
    const button = handle(name);
    button.setPointerCapture = () => undefined;
    await fireEvent.pointerDown(button, { clientY: 230, isPrimary: true, button: 0 });
    await fireEvent.pointerMove(button, { clientY: 230 + by });
    await fireEvent[last](button);
    await fireEvent.click(button);
  };
  const names = () =>
    page()
      .getAllByRole('button', { name: /^Move / })
      .map((x) => x.ariaLabel);
  const before = ['Move Barbell squat, 1 of 2', 'Move Barbell bench press, 2 of 2'];
  const after = ['Move Barbell bench press, 1 of 2', 'Move Barbell squat, 2 of 2'];

  await pull('Barbell squat', 20);
  expect(names()).toEqual(before);
  await pull('Barbell squat', 50, 'pointerCancel');
  expect(names()).toEqual(before);
  await pull('Barbell squat', 50);
  expect(names()).toEqual(after);
  expect(page().queryByRole('dialog')).toBeNull();
  await fireEvent.keyDown(handle('Barbell squat'), { key: 'ArrowUp' });
  await waitFor(() => expect(names()).toEqual(before));
  await fireEvent.keyDown(handle('Barbell squat'), { key: 'ArrowDown' });
  await waitFor(() => expect(names()).toEqual(after));
  expect(handle('Barbell squat')).toHaveFocus();
  await tap('Start workout');
  await title('Gym');
  expect(app.asked('gym_start')).toMatchObject([{ exercises: [target('bench'), target('squat')] }]);
});
