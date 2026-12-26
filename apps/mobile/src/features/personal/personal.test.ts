import { fireEvent, screen, waitFor } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import { today } from '../../lib/dates';
import type { PersonalSaveRequest, PersonalView } from '../../lib/ipc';
import { router } from '../../lib/router.svelte';
import { button, closeApp, fail, goBack, open, page, tab, tap, title, type } from '../../test/app';
import { coached, coachView, healthStatus, personalProfile, personalView } from '../../test/fitness';
import { NOTHING } from './form';

afterEach(closeApp);

/** A core that keeps what is saved. */
async function start(view: PersonalView, handlers: Parameters<typeof open>[1] = {}) {
  const state = { view };
  const app = await open('SIGNED_IN', {
    personal_get: () => state.view,
    personal_save: ({ profile, step, isFinished }: PersonalSaveRequest) =>
      (state.view = { ...state.view, profile, step, isFinished }),
    ...handlers,
  });
  return { ...app, state };
}
const fresh = () => personalView({ profile: NOTHING, step: null, isFinished: false, bmi: null, missing: [] });
const pick = async (role: 'radio' | 'checkbox', name: string) =>
  void (await fireEvent.click(await page().findByRole(role, { name })));

test('the steps open once by themselves, are saved one by one and end with a plan', async () => {
  const { state, asked } = await start(fresh(), { health_status: () => healthStatus() });
  await title('What do you want to reach?');
  await waitFor(() => expect(state.view.step).toBe('GOALS'));
  // Rust refuses a request with other fields.
  expect(asked('personal_save')).toEqual([{ profile: NOTHING, step: 'GOALS', isFinished: false }]);
  expect(page().getByText('Step 1 of 9')).toBeInTheDocument();
  await pick('checkbox', 'Lose weight');
  await pick('checkbox', 'Build muscle');
  expect(page().getByText('Most important')).toBeInTheDocument();
  await tap('Continue');

  await title('How much have you trained?');
  expect(state.view).toMatchObject({ step: 'LEVEL', profile: { goals: ['LOSE_WEIGHT', 'MUSCLE'] } });
  await pick('radio', 'Beginner');
  await tap('Continue');

  await title('About your body');
  await type('Height in cm', '171');
  await type('Weight in kg', '65,5');
  await tap('Continue');

  await title('What do you want to train most?');
  expect(state.view.profile).toMatchObject({ age: null, heightCm: 171, weightG: 65_500, level: 'BEGINNER' });
  await page().findByRole('checkbox', { name: 'Chest' });
  await fireEvent.click(document.querySelector('[data-current] [data-muscle=CHEST]') as Element);
  expect(page().getByRole('checkbox', { name: 'Chest' })).toBeChecked();
  await pick('checkbox', 'Core');
  await tap('Continue');

  await title('What do you like to do?');
  await pick('checkbox', 'Running');
  await tap('Continue');
  await title('What can you train with?');
  await pick('radio', 'Dumbbells');
  await tap('Continue');
  await title('How often do you want to train?');
  await pick('radio', '4 days');
  await tap('Continue');
  await title('When should we remind you?');
  await pick('radio', 'No reminder');
  await tap('Continue');
  await title('Connect Health Connect?');
  await button('Choose and connect');
  await tap('Continue');

  await title('You are ready');
  expect(state.view.isFinished).toBe(true);
  expect(state.view.profile).toEqual({
    age: null,
    heightCm: 171,
    weightG: 65_500,
    level: 'BEGINNER',
    goals: ['LOSE_WEIGHT', 'MUSCLE'],
    muscles: ['CHEST', 'CORE'],
    activities: ['RUNNING'],
    equipment: 'DUMBBELLS',
    minutes: 45,
    weekdays: [1, 2, 4, 5],
    workoutTime: '18:00',
    reminderMinutes: null,
  });
  await button(/^Suggested for you Build muscle/);
  await tap('Start training');
  await title('Training');
  expect(router.stack).toHaveLength(1);
  // The favorite way to train comes first.
  const ways = page()
    .getAllByRole('button')
    .map((one) => one.textContent?.trim());
  expect(ways.indexOf('Run')).toBeLessThan(ways.indexOf('Gym workout'));
});

test('a step can be skipped, and the rest can wait', async () => {
  const { state, asked } = await start(fresh());
  await title('What do you want to reach?');
  await pick('checkbox', 'Build muscle');
  await tap('Skip this step');
  await title('How much have you trained?');
  expect(state.view.profile.goals).toEqual([]);
  await tap('Go on later');
  await title('Training');
  expect(router.stack).toHaveLength(1);
  await tap(/^About your training/);
  await title('How much have you trained?');
  goBack();
  await title('Training');
  expect(asked('personal_save').length).toBe(2);
});

test('nothing opens by itself for a person who saw the steps, and training is first', async () => {
  const { asked } = await start(personalView({ step: 'MUSCLES', isFinished: false }));
  await title('Training');
  await button(/^About your training\s*Step 4 of 9/);
  expect(asked('personal_save')).toEqual([]);
  const names = screen.getByRole('navigation').querySelectorAll('button');
  expect([...names].map((one) => one.textContent?.trim())).toEqual([
    'Training',
    'AI coach',
    'Feed',
    'Profile',
  ]);
});

test('a refused value is explained and kept', async () => {
  await start(personalView(), { personal_save: () => fail('VALIDATION', ['age', 'outOfRange']) });
  await router.push({ name: 'personalize', step: 'BODY' });
  await waitFor(() => expect(page().getByLabelText('Age')).toHaveValue('36'));
  await type('Age', '12');
  await tap('Continue');
  expect(await page().findByText('Enter 18 to 100 years.')).toBeInTheDocument();
  expect(page().getByLabelText('Age')).toHaveValue('12');
});

test('every value can be changed and removed in the settings', async () => {
  const { state } = await start(personalView());
  await tab('Profile');
  await tap('Settings');
  await tap(/^About your training/);
  await title('About your training');
  await tap(/^Age, height and weight\s*36 years, 171 cm, 65.5 kg/);
  await title('About your body');
  expect(page().queryByText(/^Step/)).toBeNull();
  await waitFor(() => expect(page().getByLabelText('Weight in kg')).toHaveValue('65.5'));
  await type('Weight in kg', '70');
  await tap('Save');
  await title('About your training');
  await tap(/^Age, height and weight\s*36 years, 171 cm, 70 kg/);
  await tap('Remove these values');
  await title('About your training');
  await button(/^Age, height and weight\s*Not entered/);
  // The rest, and that the steps are finished, stays.
  expect(state.view).toMatchObject({ isFinished: true, step: 'RESULT', profile: { goals: ['MUSCLE'] } });
});

test('a ready-made plan is shown before it is saved', async () => {
  const { asked } = await start(personalView({ profile: personalProfile({ workoutTime: '06:30' }) }), {
    coach_get: () => coachView(coached),
    coach_save_plan: () => coachView(coached),
  });
  await tab('Training');
  await tap(/^Ready-made plans/);
  await title('Ready-made plans');
  expect(await page().findByText('22.4')).toBeInTheDocument();
  expect(page().getAllByText('Normal weight').length).toBeGreaterThan(0);
  await tap(/^Suggested for you Build muscle/);
  await title('Build muscle');
  expect(await page().findByText('Monday: Whole body A')).toBeInTheDocument();
  expect(page().getByText(/^This replaces your plan/)).toBeInTheDocument();
  expect(page().getByText(/reminder: 30 minutes before/)).toBeInTheDocument();
  expect(asked('coach_save_plan')).toEqual([]);
  await tap('Use this plan');
  await title('Ready-made plans');
  expect(asked('coach_save_plan')).toMatchObject([
    {
      startDate: today(),
      localTime: '06:30',
      weeks: 4,
      draft: { days: [{ weekday: 1, name: 'Whole body A' }] },
    },
  ]);
});

test('without height and weight there are plans too', async () => {
  await start(personalView({ bmi: null }));
  await tap(/^Ready-made plans/);
  await title('Ready-made plans');
  await button(/^Gentle start/);
  await tap('Enter height and weight');
  await title('About your body');
});
