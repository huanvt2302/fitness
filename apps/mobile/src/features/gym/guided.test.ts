import { waitFor } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import type { GymWorkout, WorkoutExercise } from '../../lib/ipc';
import { router } from '../../lib/router.svelte';
import { answer, button, closeApp, fail, later, open, page, tab, tap, title } from '../../test/app';
import { bench, detail, gym, inWorkout, own, session, squat } from '../../test/fitness';

afterEach(closeApp);

/** The rules of `domain::guided`, as far as the screen needs them. */
class Core {
  now: GymWorkout;
  state: 'RECORDING' | 'PAUSED' = 'RECORDING';
  #sets = 0;

  constructor(...exercises: WorkoutExercise[]) {
    this.now = {
      ...gym(...exercises),
      sessionType: 'GUIDED_WORKOUT',
      currentExerciseId: exercises[0]?.id ?? null,
    };
  }

  #change(id: string, sets: (old: WorkoutExercise['sets']) => WorkoutExercise['sets']) {
    const exercises = this.now.exercises.map((one) => {
      if (one.id !== id) return one;
      const changed = sets(one.sets);
      return { ...one, sets: changed, isComplete: changed.length >= (one.targetSets ?? 1) };
    });
    this.now = { ...this.now, exercises };
  }

  current = () =>
    session({ source: 'GYM', activityType: 'GYM', title: 'Leg day', state: this.state, gym: this.now });

  handlers = {
    session_current: this.current,
    guided_set_done: ({ workoutExerciseId: id }: { workoutExerciseId: string }) => {
      const completedAtMs = ++this.#sets;
      this.#change(id, (old) => [
        ...old,
        { id: `set${completedAtMs}`, reps: null, weightG: null, completedAtMs },
      ]);
      const { exercises } = this.now;
      const at = exercises.findIndex((one) => one.id === id);
      const next = exercises[at]?.isComplete
        ? [...exercises.slice(at), ...exercises.slice(0, at)].find((one) => !one.isComplete)
        : exercises[at];
      const restEndsAtMs = next ? Date.now() + 90_000 : null;
      this.now = { ...this.now, currentExerciseId: next?.id ?? id, restEndsAtMs };
      return this.now;
    },
    guided_show: ({ workoutExerciseId }: { workoutExerciseId: string }) =>
      (this.now = { ...this.now, currentExerciseId: workoutExerciseId }),
    gym_rest: ({ seconds }: { seconds: number }) =>
      (this.now = { ...this.now, restEndsAtMs: seconds ? Date.now() + seconds * 1000 : null }),
    gym_set_delete: ({ setId }: { setId: string }) => {
      const from = this.now.exercises.find(({ sets }) => sets.some(({ id }) => id === setId))?.id ?? '';
      this.#change(from, (old) => old.filter(({ id }) => id !== setId));
      return (this.now = { ...this.now, currentExerciseId: from, restEndsAtMs: null });
    },
    session_pause: () => {
      this.state = 'PAUSED';
      this.now = { ...this.now, restEndsAtMs: null };
      return this.current();
    },
    session_resume: () => {
      this.state = 'RECORDING';
      return this.current();
    },
    session_finish: () => {
      const exercises = this.now.exercises.filter(({ sets }) => sets.length);
      return detail(
        { activityType: 'GYM', source: 'GYM' },
        { gym: { ...this.now, exercises, isOpen: false } },
      );
    },
  };
}

async function openGuided(core: Core, more: Parameters<typeof open>[1] = {}) {
  const app = await open('SIGNED_IN', { ...core.handlers, ...more });
  await tab('Training');
  await tap('Continue');
  await title(core.now.exercises[0]?.exercise.name === 'Wall sit' ? 'Wall sit' : 'Barbell bench press');
  return app;
}
const see = (text: string | RegExp) => waitFor(() => expect(page().getByText(text)).toBeInTheDocument());

test('one exercise is shown, and one tap completes a set and starts the rest', async () => {
  const app = await openGuided(new Core(inWorkout(bench), inWorkout(squat)));
  await see('Set 1 of 3');
  await see('Planned: 8 repetitions');
  await see('Chest');
  await see('Exercise 1 of 2');
  expect(page().queryByText('Barbell squat')).toBeNull();
  // Nothing asks for a number.
  expect(document.querySelector('[data-current] input')).toBeNull();
  await tap('Complete set');
  await title('Rest');
  expect(page().getByRole('timer', { name: '' })).toBeInTheDocument();
  await see('1:30');
  await see('Set 2 of 3');
  expect(app.asked('guided_set_done')).toEqual([
    { sessionId: 's1', workoutExerciseId: 'in-bench', number: 1 },
  ]);
  await tap('+30 s');
  await see('2:00');
  expect(app.asked('gym_rest')).toEqual([{ sessionId: 's1', seconds: 120 }]);
  await tap('Skip rest');
  await title('Barbell bench press');
  await see('Set 2 of 3');
});

test('a rest that ends completes nothing, and the next set waits', async () => {
  const core = new Core(inWorkout(bench));
  core.now = { ...core.now, restEndsAtMs: Date.now() + 700 };
  const app = await open('SIGNED_IN', core.handlers);
  await router.push({ name: 'session' });
  await title('Rest');
  await waitFor(() => expect(page().getByText('Set 1 of 3')).toBeInTheDocument(), { timeout: 3000 });
  await title('Barbell bench press');
  expect(app.asked('guided_set_done')).toEqual([]);
  // The focus does not stay on a button that is gone.
  await waitFor(() => expect(document.activeElement).toBe(page().getByRole('heading', { level: 1 })));
});

test('moving on completes nothing, and what was passed over comes again', async () => {
  const one = { targetSets: 1 };
  const core = new Core(inWorkout(bench, one), inWorkout(squat, one));
  const app = await openGuided(core, {
    activity_get: () =>
      detail({ activityType: 'GYM', source: 'GYM', sessionType: 'GUIDED_WORKOUT' }, { gym: core.now }),
  });
  expect(await button('Previous exercise')).toHaveAttribute('aria-disabled', 'true');
  await tap('Next exercise');
  await title('Barbell squat');
  expect(app.asked('guided_set_done')).toEqual([]);
  await tap('Complete set');
  await title('Rest');
  await see('Barbell bench press');
  await tap('Skip rest');
  await title('Barbell bench press');
  await tap('Next exercise');
  await see('Completed');
  await tap('Go on: Barbell bench press');
  await title('Barbell bench press');
  await tap('Complete set');
  await see('All exercises are completed.');
  // The workout does not end by itself.
  expect(app.asked('session_finish')).toEqual([]);
  await button('Finish workout');
  expect(page().getAllByRole('button', { name: 'Finish workout' })).toHaveLength(1);
  await tap('Finish workout');
  await see('Workout done');
  expect(app.asked('session_finish')).toEqual([
    { sessionId: 's1', title: 'Leg day', notes: null, activeMs: null, distanceM: null },
  ]);
});

test('a set by mistake is undone during its rest, also after the exercise has changed', async () => {
  const app = await openGuided(new Core(inWorkout(bench, { targetSets: 1 }), inWorkout(squat)));
  expect(page().queryByRole('button', { name: 'Undo set' })).toBeNull();
  await tap('Complete set');
  await see('Barbell squat');
  await tap('Undo set');
  await title('Barbell bench press');
  await see('Set 1 of 1');
  expect(app.asked('gym_set_delete')).toEqual([{ sessionId: 's1', setId: 'set1' }]);
});

test('during a pause the way back is the main button', async () => {
  await openGuided(new Core(inWorkout(bench)));
  await tap('Pause');
  await see('Paused');
  expect(page().queryByRole('button', { name: 'Complete set' })).toBeNull();
  await tap('Resume');
  await button('Complete set');
});

test('two quick taps complete one set, and an error keeps the place', async () => {
  const core = new Core(inWorkout(bench));
  const { answer: slow, arrive } = later<GymWorkout>();
  const app = await openGuided(core, { guided_set_done: () => slow });
  await tap('Complete set');
  await tap(/Complete set/);
  expect(app.asked('guided_set_done')).toHaveLength(1);
  arrive(core.handlers.guided_set_done({ workoutExerciseId: 'in-bench' }));
  await title('Rest');
  app.replace({ gym_rest: () => fail('STORAGE') });
  await tap('Skip rest');
  expect(await page().findByRole('alert')).toBeInTheDocument();
  await title('Rest');
});

test('ending early names what is missing, and the summary does not call it completed', async () => {
  const app = await openGuided(new Core(inWorkout(bench), inWorkout(squat)));
  await tap('Complete set');
  await tap('Finish workout');
  app.replace({
    activity_get: () =>
      detail(
        { activityType: 'GYM', source: 'GYM', sessionType: 'GUIDED_WORKOUT', activeMs: 4_500_000 },
        {
          gym: {
            ...gym(inWorkout(bench, { sets: [{ id: 'x', reps: null, weightG: null, completedAtMs: 1 }] })),
            isOpen: false,
          },
        },
      ),
  });
  await answer('Finish workout');
  await see('Workout done');
  await see('1 h 15 min');
  await see('1 of 3 sets');
  expect(page().getByText('Completed exercises').nextElementSibling).toHaveTextContent('0');
  // Nothing is made up, and the coach is not asked about a workout without numbers.
  expect(page().queryByText(/\d (kg|repetition)/)).toBeNull();
  expect(app.asked('coach_review_get')).toEqual([]);
  await tap('Add weights and repetitions');
  await see('Set 1: done');
});

test('without a set, only the time can be saved, or nothing', async () => {
  const app = await openGuided(new Core(inWorkout(bench)));
  await tap('Finish workout');
  await answer('Cancel');
  await waitFor(() => expect(document.querySelector('[role=dialog]')).toBeNull());
  expect(app.asked('session_finish')).toEqual([]);
  await tap('Finish workout');
  await answer('Discard workout');
  await waitFor(() => expect(app.asked('session_discard')).toEqual([{ sessionId: 's1' }]));
  await title('Training');
});

test('a time that is not sure is checked before it is saved', async () => {
  const core = new Core(inWorkout(bench, { targetSets: 1 }));
  const app = await openGuided(core, {
    session_current: () => ({ ...core.current(), timeUncertain: true }),
  });
  await tap('Complete set');
  await see('All exercises are completed.');
  await tap('Finish workout');
  await button('Save workout');
  expect(app.asked('session_finish')).toEqual([]);
});

test('the screen stays on only by choice, and only in front of the workout', async () => {
  const app = await openGuided(new Core(inWorkout(bench)));
  expect(app.asked('screen_keep_on')).toEqual([]);
  await tap('More for this workout');
  await answer('Keep screen on');
  await waitFor(() => expect(app.asked('screen_keep_on')).toEqual([{ on: true }]));
  expect(app.asked('settings_update')).toMatchObject([{ keepScreenOn: true }]);
  await tap('Back');
  await title('Training');
  await waitFor(() => expect(app.asked('screen_keep_on')).toEqual([{ on: true }, { on: false }]));
});

test('an own exercise without a plan has no picture and no goal', async () => {
  const plain = { targetSets: null, targetReps: null, restSeconds: null };
  await openGuided(new Core(inWorkout(own, plain)));
  await see('Set 1');
  expect(document.querySelector('[data-current] img')).toBeNull();
  expect(page().queryByText(/Planned/)).toBeNull();
});
