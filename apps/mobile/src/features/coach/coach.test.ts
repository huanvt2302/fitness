import { waitFor } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import { today } from '../../lib/dates';
import type { AiSettingsRequest, CoachDraft } from '../../lib/ipc';
import { router } from '../../lib/router.svelte';
import {
  answer,
  button,
  choose,
  closeApp,
  fail,
  later,
  open,
  page,
  tab,
  tap,
  title,
  type,
} from '../../test/app';
import {
  aiSettings,
  coached,
  coachReview,
  coachView,
  detail,
  gym,
  inWorkout,
  session,
  squat,
  workoutReview,
} from '../../test/fitness';

afterEach(closeApp);

const draft: CoachDraft = {
  summary: 'Start light.',
  progression: 'Add a little.',
  days: [
    {
      weekday: 1,
      name: 'Day A',
      focus: 'Legs',
      exercises: [{ exercise: 'back-squat', sets: 3, reps: 8, restSeconds: 90 }],
    },
  ],
};
const status = { service: 'Google', used: 2, limit: 10, isAdmin: false };
const set = { id: 'set', reps: 8, weightG: 60_000, completedAtMs: 0 };
const done = gym(inWorkout(squat, { sets: [set] }));
const finished = detail({ activityType: 'GYM', source: 'GYM' }, { gym: { ...done, isOpen: false } });

async function openCoach(handlers: Parameters<typeof open>[1]) {
  const app = await open('SIGNED_IN', { exercise_list: () => [squat], ...handlers });
  await tab('Activity');
  await tap(/^AI coach/);
  await title('AI coach');
  return app;
}

test('nothing can be asked before the person has read what is sent and agreed', async () => {
  let view = coachView();
  const app = await openCoach({
    coach_get: () => view,
    coach_agree: () => (view = coachView({ agreement: { service: 'Google', afterEachWorkout: true } })),
  });
  expect(await page().findByText(/^Never sent: your name/)).toBeInTheDocument();
  expect(page().queryByRole('button', { name: 'Make a plan with AI' })).toBeNull();
  page()
    .getByLabelText<HTMLInputElement>(/^Send every gym workout/)
    .click();
  await tap('Agree and use Google');
  await button('Make a plan with AI');
  expect(app.asked('coach_agree')).toEqual([{ service: 'Google', afterEachWorkout: true }]);
});

test('another service needs a new agreement, and what is saved stays', async () => {
  await openCoach({
    coach_get: () => coachView(coached),
    coach_service: () => ({ ...status, service: 'OpenAI' }),
  });
  expect(await page().findByText(/^The service was Google and is now OpenAI/)).toBeInTheDocument();
  expect(page().getByText('Next time: 62.5 kg')).toBeInTheDocument();
  expect(page().queryByRole('button', { name: 'Make another plan' })).toBeNull();
  // Nothing is sent to the old service any more, so the screen must not say so.
  expect(page().queryByText(/^You agreed to use/)).toBeNull();
});

test('without a connection or a service the saved plan can be read', async () => {
  const app = await openCoach({ coach_get: () => coachView(coached), coach_service: () => fail('OFFLINE') });
  expect(await page().findByText('Monday: Day A')).toBeInTheDocument();
  expect(page().getByText('Barbell squat')).toBeInTheDocument();
  expect(page().queryByRole('button', { name: /^Make/ })).toBeNull();
  app.replace({ coach_service: () => ({ ...status, service: null }) });
  await tap('Try again');
  expect(await page().findByText(/^The AI coach is not switched on/)).toBeInTheDocument();
});

test('a plan is asked for with the entered values, shown, and saved only after a tap', async () => {
  const app = await openCoach({
    coach_get: () => coachView({ agreement: { service: 'Google', afterEachWorkout: false } }),
    coach_service: () => status,
    coach_ask_plan: () => draft,
    coach_save_plan: () => coachView(coached),
  });
  await tap('Make a plan with AI');
  await title('Make a plan with AI');
  await tap('Ask for a plan');
  expect(await page().findByText('This is needed.')).toBeInTheDocument();
  await type('Weight in kg', '65,5');
  await type('Height in cm', '171');
  await choose('Goal', 'MUSCLE');
  await tap('Ask for a plan');
  expect(await page().findByText('Monday: Day A')).toBeInTheDocument();
  expect(page().getByText('3 × 8, rest 90 s')).toBeInTheDocument();
  await waitFor(() => expect(page().getByRole('heading', { name: 'Proposed plan' })).toHaveFocus());
  expect(app.asked('coach_ask_plan')).toEqual([
    {
      profile: {
        heightCm: 171,
        weightG: 65_500,
        goal: 'MUSCLE',
        level: 'BEGINNER',
        equipment: 'GYM',
        minutes: 45,
        weekdays: [1, 3, 5],
      },
      language: 'EN',
    },
  ]);
  expect(app.asked('coach_save_plan')).toEqual([]);

  await tap('Change my values');
  expect(await page().findByLabelText('Height in cm')).toHaveValue('171');
  await tap('Ask for a plan');
  await choose('How long', '8');
  await tap('Use this plan');
  await title('AI coach');
  expect(app.asked('coach_save_plan')).toEqual([{ draft, startDate: today(), localTime: '18:00', weeks: 8 }]);
});

test('a refused request keeps what was typed', async () => {
  const app = await open('SIGNED_IN', {
    coach_get: () => coachView(coached),
    coach_ask_plan: () => fail('VALIDATION', ['bodyWeightG', 'outOfRange']),
  });
  await router.push({ name: 'coach-new' });
  await tap('Ask for a plan');
  expect(await page().findByText('Enter 30 to 300 kg.')).toBeInTheDocument();
  app.replace({ coach_ask_plan: () => fail('CAPABILITY_UNAVAILABLE', ['ai', 'busy']) });
  await tap('Ask for a plan');
  expect(await page().findByText('The AI is busy. Try again in a minute.')).toBeInTheDocument();
  expect(page().getByLabelText('Weight in kg')).toHaveValue('65.5');
});

test('ending a plan and stopping are asked first', async () => {
  let view = coachView(coached);
  const app = await openCoach({
    coach_get: () => view,
    coach_end_plan: () => (view = { ...view, plan: null }),
    coach_withdraw: () => (view = { ...view, agreement: null }),
  });
  await tap('End this plan');
  await answer('End this plan');
  await waitFor(() => expect(page().queryByText('Monday: Day A')).toBeNull());
  await tap('Stop sending');
  await answer('Stop sending');
  await button('Agree and use Google');
  expect(app.asked('coach_withdraw')).toHaveLength(1);
});

async function openWorkout(each: boolean, isNew: boolean, handlers: Parameters<typeof open>[1] = {}) {
  let review = workoutReview();
  const app = await open('SIGNED_IN', {
    session_current: () => (isNew ? session({ source: 'GYM', activityType: 'GYM', gym: done }) : null),
    session_finish: () => finished,
    activity_get: () => finished,
    coach_get: () => coachView({ agreement: { service: 'Google', afterEachWorkout: each } }),
    coach_review_get: () => review,
    coach_review_ask: () => (review = workoutReview({ review: coachReview, canUse: true })),
    coach_review_use: () => {
      review = { ...review, canUse: false, isUsed: true };
      return coachView();
    },
    ...handlers,
  });
  await router.push(isNew ? { name: 'session' } : { name: 'activity-view', id: 'a1' });
  if (isNew) {
    await tap('Finish');
    await tap('Save workout');
    await waitFor(() => expect(router.screen.route.name).toBe('activity-view'));
  }
  return app;
}

test('a finished workout is reviewed by itself once, when the person chose this', async () => {
  const app = await openWorkout(true, true);
  expect(await page().findByText('A good workout.')).toBeInTheDocument();
  expect(page().getByText('4 × 8, rest 120 s, 62.5 kg')).toBeInTheDocument();
  expect(app.asked('coach_review_ask')).toEqual([{ sessionId: 'a1', language: 'EN' }]);
  await tap('Use these targets');
  expect(await page().findByText('These targets are in your plan')).toBeInTheDocument();
  expect(page().queryByRole('button', { name: 'Use these targets' })).toBeNull();
  expect(app.asked('coach_review_ask')).toHaveLength(1);
});

test('a failed review is not repeated by itself', async () => {
  const app = await openWorkout(true, true, { coach_review_ask: () => fail('OFFLINE') });
  expect(await page().findByRole('alert')).toBeInTheDocument();
  expect(app.asked('coach_review_ask')).toHaveLength(1);
  await tap('Review this workout');
  await waitFor(() => expect(app.asked('coach_review_ask')).toHaveLength(2));
});

test.each([
  [false, true],
  [true, false],
])('otherwise nothing is sent without a tap (each %s, just finished %s)', async (each, isNew) => {
  const app = await openWorkout(each, isNew);
  await button('Review this workout');
  expect(page().getByText('What is sent')).toBeInTheDocument();
  expect(app.asked('coach_review_ask')).toEqual([]);
});

test('without an agreement a workout only links to the coach', async () => {
  const app = await openWorkout(true, true, { coach_get: () => coachView() });
  await button(/^Open the AI coach/);
  expect(page().queryByRole('button', { name: 'Review this workout' })).toBeNull();
  expect(app.asked('coach_review_ask')).toEqual([]);
});

test('only an administrator sees the administration', async () => {
  const app = await open('SIGNED_IN', {});
  await router.push({ name: 'settings' });
  await waitFor(() => expect(app.asked('coach_service')).toHaveLength(1));
  expect(page().queryByRole('button', { name: 'AI administration' })).toBeNull();
  await router.back();
  app.replace({ coach_service: () => ({ ...status, isAdmin: true }), ai_settings_get: () => aiSettings() });
  await router.push({ name: 'settings' });
  await tap('AI administration');
  await title('AI administration');
});

test('switching the coach on shows at once on the screen below', async () => {
  let service: string | null = null;
  await openCoach({
    coach_service: () => ({ ...status, service, isAdmin: true }),
    ai_settings_get: () => aiSettings({ isOn: false }),
    ai_settings_save: () => {
      service = 'Google';
      return aiSettings();
    },
  });
  await tap('AI administration');
  await title('AI administration');
  await tap('Save');
  await page().findByText('Use today');
  await router.back();
  await button('Agree and use Google');
});

test('a key is sent once, then forgotten by the screen', async () => {
  const app = await open('SIGNED_IN', {
    ai_settings_get: () => aiSettings({ keyEnd: null, model: '', isOn: false }),
    ai_models: () => [{ id: 'model-b', name: 'Model B' }],
    ai_settings_save: () => aiSettings({ provider: 'ANTHROPIC', model: 'model-b', keyEnd: '4321' }),
    ai_test: () => ({ ms: 1240 }),
  });
  await router.push({ name: 'ai-admin' });
  await choose('Service', 'ANTHROPIC');
  const key = page().getByLabelText('Secret key');
  expect(key).toHaveAttribute('type', 'password');
  await type('Secret key', ' invented-key-4321 ');
  await tap('Load the models');
  await waitFor(() => expect(page().getByLabelText('Model').tagName).toBe('SELECT'));
  await choose('Model', 'model-b');
  page().getByLabelText<HTMLInputElement>('The AI coach is on for everyone').click();
  await tap('Save');
  expect(await page().findByText(/^The saved key ends with 4321/)).toBeInTheDocument();
  expect(page().getByLabelText('Secret key')).toHaveValue('');
  const request: AiSettingsRequest = {
    isOn: true,
    provider: 'ANTHROPIC',
    address: '',
    model: 'model-b',
    apiKey: 'invented-key-4321',
    dailyLimit: 10,
  };
  expect(app.asked('ai_settings_save')).toEqual([request]);
  await tap('Test the saved settings');
  expect(await page().findByText('The service answered in 1.2 s.')).toBeInTheDocument();
});

test.each([
  [{ keyEnd: '' }, 'A key is saved. Leave this empty to keep it.', 1],
  [{ keyEnd: null, isKeyReadable: false }, 'The saved key cannot be read any more. Enter it again.', 0],
])('the state of the saved key has words (%o)', async (state, text, tests) => {
  await open('SIGNED_IN', { ai_settings_get: () => aiSettings(state) });
  await router.push({ name: 'ai-admin' });
  expect(await page().findByText(text)).toBeInTheDocument();
  expect(page().queryAllByRole('button', { name: 'Test the saved settings' })).toHaveLength(tests);
});

test('an own address is only sent for a compatible service, and errors have words', async () => {
  const app = await open('SIGNED_IN', {
    ai_settings_get: () => aiSettings(),
    ai_models: () => fail('CAPABILITY_UNAVAILABLE', ['ai', 'keyRefused']),
    ai_settings_save: () => fail('VALIDATION', ['address', 'format']),
  });
  await router.push({ name: 'ai-admin' });
  await tap('Load the models');
  expect(await page().findByText('The service refused the key. Check it.')).toBeInTheDocument();
  await choose('Service', 'COMPATIBLE');
  await type('Address', 'http://here');
  await tap('Save');
  expect(await page().findByText(/^Enter a public address/)).toBeInTheDocument();
  await choose('Service', 'GOOGLE');
  await tap('Save');
  await waitFor(() => expect(app.asked('ai_settings_save')).toHaveLength(2));
  expect(app.asked('ai_settings_save')).toMatchObject([{ address: 'http://here' }, { address: '' }]);
});

test('without the secret of the server there is nothing to enter', async () => {
  await open('SIGNED_IN', { ai_settings_get: () => aiSettings({ hasSecret: false, keyEnd: null }) });
  await router.push({ name: 'ai-admin' });
  expect(await page().findByText(/^The server cannot store a key yet/)).toBeInTheDocument();
  expect(page().queryByLabelText('Secret key')).toBeNull();
});

test('an answer that arrives after leaving changes nothing', async () => {
  const slow = later<CoachDraft>();
  await open('SIGNED_IN', { coach_get: () => coachView(coached), coach_ask_plan: () => slow.answer });
  await router.push({ name: 'coach-new' });
  await tap('Ask for a plan');
  await router.back();
  slow.arrive(draft);
  await slow.answer;
  expect(router.screen.route.name).toBe('feed');
});
