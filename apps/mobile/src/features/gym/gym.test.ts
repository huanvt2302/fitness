import { readFileSync } from 'node:fs';

import { waitFor } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import { messages } from '../../lib/i18n';
import type { GymWorkout, RoutineSaveRequest } from '../../lib/ipc';
import { answer, button, closeApp, fail, open, openLink, page, tab, tap, title, type } from '../../test/app';
import { bench, detail, gym, inWorkout, own, session, squat } from '../../test/fitness';

afterEach(closeApp);

test('every exercise that the migration adds has a name in both languages', () => {
  const sql = readFileSync('../../crates/mobile-core/migrations/0004_personal_fitness.sql', 'utf8');
  const keys = [...sql.matchAll(/\('[0-9a-f-]{36}',\s*'([a-z-]+)'/g)].map((match) => `exercise.${match[1]}`);
  expect(keys).toHaveLength(40);
  expect(
    Object.keys(messages.en)
      .filter((key) => key.startsWith('exercise.'))
      .sort(),
  ).toEqual(keys.sort());
});

async function openWorkout(workout: GymWorkout) {
  const now = { workout };
  const app = await open('SIGNED_IN', {
    session_current: () => session({ source: 'GYM', activityType: 'GYM', gym: now.workout }),
    exercise_list: () => [bench, squat, own],
    gym_set_save: ({ setId, reps, weightG }) => {
      const [first] = now.workout.exercises;
      if (!first) throw new Error('no exercise');
      const set = { id: setId ?? `set${first.sets.length + 1}`, reps, weightG, completedAtMs: 0 };
      const sets = setId ? first.sets.map((old) => (old.id === setId ? set : old)) : [...first.sets, set];
      const suggested = { suggestedReps: 6, suggestedWeightG: 62_500 };
      now.workout = {
        ...gym({ ...first, sets, ...suggested }),
        restEndsAtMs: setId ? null : Date.now() + 90_000,
      };
      return now.workout;
    },
    gym_set_delete: () => (now.workout = gym(inWorkout(bench))),
    gym_exercise_add: () => (now.workout = gym(...now.workout.exercises, inWorkout(squat))),
    gym_exercise_remove: () => (now.workout = gym()),
    gym_rest: ({ seconds }) => ({
      ...now.workout,
      restEndsAtMs: seconds ? Date.now() + seconds * 1000 : null,
    }),
  });
  await tab('Training');
  await tap('Continue');
  await title('Gym');
  return app;
}

test('a set is saved in grams, then the next one is suggested and the rest begins', async () => {
  const app = await openWorkout(gym(inWorkout(bench)));
  expect(await page().findByRole('heading', { name: 'Barbell bench press' })).toBeInTheDocument();
  expect(page().getByLabelText('Weight (kg)')).toHaveValue('60');
  await type('Weight (kg)', '61,25');
  await tap('Set done, Barbell bench press');
  expect(await page().findByRole('button', { name: /Set 1: 8 × 61.25 kg/ })).toBeInTheDocument();
  expect(app.asked('gym_set_save')).toEqual([
    { sessionId: 's1', workoutExerciseId: 'in-bench', setId: null, reps: 8, weightG: 61_250 },
  ]);
  expect(page().getByLabelText('Repetitions')).toHaveValue('6');
  expect(page().getByLabelText('Weight (kg)')).toHaveValue('62.5');
  await tap('+30 s');
  expect(app.asked('gym_rest')).toEqual([{ sessionId: 's1', seconds: 120 }]);
  await tap('End rest');
  await waitFor(() => expect(page().queryByRole('button', { name: 'End rest' })).toBeNull());
});

test('wrong numbers stay in their field and nothing is sent', async () => {
  const app = await openWorkout(gym(inWorkout(bench)));
  await type('Weight (kg)', 'heavy');
  await tap('Set done, Barbell bench press');
  expect(await page().findByText('Enter a number.')).toBeInTheDocument();
  expect(page().getByLabelText('Weight (kg)')).toHaveValue('heavy');
  await type('Weight (kg)', '');
  await type('Repetitions', '');
  await tap('Set done, Barbell bench press');
  expect(await page().findByText('This is needed.')).toBeInTheDocument();
  expect(app.asked('gym_set_save')).toHaveLength(0);
});

test('a done set can be changed and deleted', async () => {
  const sets = [{ id: 'set1', reps: 8, weightG: null, completedAtMs: 0 }];
  const app = await openWorkout(gym(inWorkout(bench, { sets })));
  await tap(/Set 1: 8 repetitions/);
  const [field] = await page().findAllByLabelText('Repetitions');
  if (!(field instanceof HTMLInputElement)) throw new Error('no field');
  field.value = '9';
  field.dispatchEvent(new Event('input', { bubbles: true }));
  await tap('Save');
  await tap(/Set 1: 9 repetitions/);
  expect(app.asked('gym_set_save')).toMatchObject([{ setId: 'set1', reps: 9, weightG: null }]);
  await tap('Delete set');
  await waitFor(() => expect(page().queryByText(/Set 1:/)).toBeNull());
  expect(app.asked('gym_set_delete')).toEqual([{ sessionId: 's1', setId: 'set1' }]);
});

test('an exercise is added from the list and removed after a question', async () => {
  const app = await openWorkout(gym());
  expect(await page().findByText('No exercises yet.')).toBeInTheDocument();
  await tap('Add exercise');
  await title('Choose an exercise');
  await type('Search exercises', 'squat');
  expect(page().queryByRole('button', { name: /Wall sit/ })).toBeNull();
  await tap(/Barbell squat/);
  await title('Gym');
  expect(await page().findByRole('heading', { name: 'Barbell squat' })).toBeInTheDocument();
  expect(app.asked('gym_exercise_add')).toEqual([
    { sessionId: 's1', exercises: [{ exerciseId: 'squat', targetSets: 3, targetReps: 10, restSeconds: 90 }] },
  ]);
  await tap('Remove Barbell squat');
  await answer('Remove Barbell squat');
  expect(await page().findByText('No exercises yet.')).toBeInTheDocument();
});

test('the sets of a saved workout can be corrected', async () => {
  const sets = [{ id: 'set1', reps: 5, weightG: 100_000, completedAtMs: 0 }];
  await open('SIGNED_IN', {
    activity_list: () => ({ items: [detail({ activityType: 'GYM' }).activity], nextCursor: null }),
    activity_get: () =>
      detail(
        { activityType: 'GYM', source: 'GYM' },
        { edit: 'GYM', gym: { ...gym(inWorkout(bench, { sets })), isOpen: false } },
      ),
  });
  await tab('Training');
  await tap(/^Morning run/);
  expect(await page().findByText('Set 1: 5 × 100 kg')).toBeInTheDocument();
  expect(page().queryByLabelText('Repetitions')).toBeNull();
  await tap('Change sets');
  expect(await page().findByLabelText('Repetitions')).toBeInTheDocument();
});

test('a routine keeps what was typed after an error, and is saved in its order', async () => {
  const saved: RoutineSaveRequest[] = [];
  await open('SIGNED_IN', {
    exercise_list: () => [bench, squat],
    routine_save: (request) => {
      saved.push(request);
      if (saved.length === 1) return fail('VALIDATION', ['targetSets', 'outOfRange']);
      return { id: 'r1', name: request.name, exercises: request.exercises };
    },
  });
  await openLink('Routines');
  await tap('New routine');
  await type('Name', 'Push');
  await tap('Add exercise');
  await tap(/Barbell bench press/);
  await title('New routine');
  await tap('Add exercise');
  await tap(/Barbell squat/);
  await title('New routine');
  await tap('Move Barbell squat, 2 of 2');
  await answer('Move up');
  await page().findByRole('button', { name: 'Move Barbell squat, 1 of 2' });
  const [first] = page().getAllByLabelText('Sets');
  if (!(first instanceof HTMLInputElement)) throw new Error('no field');
  first.value = '40';
  first.dispatchEvent(new Event('input', { bubbles: true }));
  await tap('Save');
  // Only the row that is wrong says so.
  expect(await page().findAllByText('This is outside of what is possible here.')).toHaveLength(1);
  expect(page().getByLabelText('Name')).toHaveValue('Push');
  await tap('Save');
  await title('Routines');
  expect(saved[1]?.exercises.map((exercise) => exercise.exerciseId)).toEqual(['squat', 'bench']);
});

test('the history of an exercise shows records and a chart that can be read as a table', async () => {
  const history = {
    exercise: bench,
    heaviest: { sessionId: 'x', date: '2027-01-04', reps: 5, weightG: 80_000 },
    mostReps: null,
    points: [
      { sessionId: 'x', date: '2027-01-04', sets: 3, topReps: 5, topWeightG: 80_000 },
      { sessionId: 'y', date: '2027-01-06', sets: 3, topReps: 12, topWeightG: null },
    ],
  };
  await open('SIGNED_IN', { exercise_list: () => [bench], exercise_history: () => history });
  await openLink('Exercises');
  await tap(/Barbell bench press/);
  await title('Barbell bench press');
  expect(await page().findByText('5 × 80 kg, Jan 4, 2027')).toBeInTheDocument();
  const chart = page().getByRole('img', { name: /January 6, 2027: Not available. Highest: 80 kg/ });
  expect(chart.querySelectorAll('rect')).toHaveLength(1);
  expect(page().getByRole('table', { hidden: true })).toHaveTextContent('Not available');
});

test('an own exercise can be made while choosing', async () => {
  const app = await openWorkout(gym());
  app.replace({ exercise_save: () => own });
  await tap('Add exercise');
  await type('Search exercises', 'Wall sit');
  await tap('New exercise');
  expect(await page().findByLabelText('Exercise name')).toHaveValue('Wall sit');
  await tap('Save');
  await title('Gym');
  expect(app.asked('exercise_save')).toEqual([{ id: null, name: 'Wall sit', muscleGroup: 'CHEST' }]);
  await waitFor(() =>
    expect(app.asked('gym_exercise_add')).toEqual([
      { sessionId: 's1', exercises: [{ exerciseId: 'own', targetSets: 3, targetReps: 10, restSeconds: 90 }] },
    ]),
  );
  expect(await button('Add exercise')).toBeInTheDocument();
});
