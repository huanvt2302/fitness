import { fireEvent, waitFor } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import { today } from '../../lib/dates';
import type { CoachDraft } from '../../lib/ipc';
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
  coached,
  coachReview,
  coachView,
  detail,
  gym,
  inWorkout,
  personalProfile,
  personalView,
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
  await tab('AI coach');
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
  let view = personalView({
    missing: ['GOALS', 'BODY'],
    profile: personalProfile({ goals: [], heightCm: null }),
  });
  const app = await openCoach({
    coach_get: () => coachView({ agreement: { service: 'Google', afterEachWorkout: false } }),
    personal_get: () => view,
    personal_save: ({ profile }) => (view = personalView({ profile })),
    coach_service: () => status,
    coach_ask_plan: () => draft,
    coach_save_plan: () => coachView(coached),
  });
  await tap('Make a plan with AI');
  await title('Make a plan with AI');
  expect(await page().findByText('The AI needs a few more values for a plan.')).toBeInTheDocument();
  expect(page().queryByRole('button', { name: 'Ask for a plan' })).toBeNull();
  // Only the steps with missing values open.
  await tap('Enter the missing values');
  await title('What do you want to reach?');
  expect(page().getByText('Step 1 of 2')).toBeInTheDocument();
  await fireEvent.click(await page().findByRole('checkbox', { name: 'Build muscle' }));
  await tap('Continue');
  await title('About your body');
  await type('Height in cm', '171');
  await tap('Save');
  await title('Make a plan with AI');
  // The age is not in the list, because it is not sent.
  expect(await page().findByText('171 cm, 65.5 kg')).toBeInTheDocument();
  await tap('Ask for a plan');
  expect(await page().findByText('Monday: Day A')).toBeInTheDocument();
  expect(page().getByText('3 × 8, rest 90 s')).toBeInTheDocument();
  await waitFor(() => expect(page().getByRole('heading', { name: 'Proposed plan' })).toHaveFocus());
  expect(app.asked('coach_ask_plan')).toEqual([{ language: 'EN' }]);
  expect(app.asked('coach_save_plan')).toEqual([]);

  await tap('Change my values');
  expect(await page().findByText('171 cm, 65.5 kg')).toBeInTheDocument();
  await tap('Ask for a plan');
  await choose('How long', '8');
  await tap('Use this plan');
  await title('AI coach');
  expect(app.asked('coach_save_plan')).toEqual([{ draft, startDate: today(), localTime: '18:00', weeks: 8 }]);
});

test('a refused request can be tried again', async () => {
  const app = await open('SIGNED_IN', {
    coach_get: () => coachView(coached),
    coach_ask_plan: () => fail('CAPABILITY_UNAVAILABLE', ['ai', 'busy']),
  });
  await router.push({ name: 'coach-new' });
  await tap('Ask for a plan');
  expect(await page().findByText('The AI is busy. Try again in a minute.')).toBeInTheDocument();
  app.replace({ coach_ask_plan: () => draft });
  await tap('Ask for a plan');
  expect(await page().findByText('Monday: Day A')).toBeInTheDocument();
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

test('an administrator is sent to the website while the coach is off', async () => {
  await openCoach({ coach_service: () => ({ ...status, service: null, isAdmin: true }) });
  expect(await page().findByText(/on the administration website/)).toBeInTheDocument();
});

test('an answer that arrives after leaving changes nothing', async () => {
  const slow = later<CoachDraft>();
  await open('SIGNED_IN', { coach_get: () => coachView(coached), coach_ask_plan: () => slow.answer });
  await router.push({ name: 'coach-new' });
  await tap('Ask for a plan');
  await router.back();
  slow.arrive(draft);
  await slow.answer;
  expect(router.screen.route.name).toBe('activity');
});
