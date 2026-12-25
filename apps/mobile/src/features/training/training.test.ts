import { waitFor } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import { fitness } from '../../lib/fitness.svelte';
import type { Recap, Training, YearRecap } from '../../lib/ipc';
import { choose, closeApp, fail, open, openLink, page, tap, title } from '../../test/app';
import { bench } from '../../test/fitness';

afterEach(closeApp);

const year = (changes: Partial<YearRecap> = {}): YearRecap => ({
  year: 2026,
  soFar: true,
  workouts: 3,
  activeMs: 7_500_000,
  activeDays: 2,
  bestWeeksInARow: 4,
  months: [
    { month: 2, workouts: 0, activeMs: 0 },
    { month: 3, workouts: 3, activeMs: 7_500_000 },
  ],
  busiestMonth: null,
  types: [
    { activityType: 'SWIMMING', workouts: 1, activeMs: 2_700_000, distanceM: null },
    { activityType: 'GYM', workouts: 2, activeMs: 4_800_000, distanceM: null },
  ],
  withoutDistance: 1,
  records: [],
  gym: null,
  ...changes,
});

async function openRecap(recap_get: (request: { year: number | null }) => Recap) {
  const app = await open('SIGNED_IN', { recap_get });
  await openLink('Progress');
  await tap('Your year');
  await title('Your year');
  return app;
}
const row = async (name: string) => (await page().findByText(name)).parentElement;

test('without a workout both screens say what will appear, also from an empty Progress', async () => {
  await openRecap(() => ({ years: [], recap: null }));
  expect(await page().findByText('Your year appears here after the first activity.')).toBeInTheDocument();
  expect(page().queryByText(/is not shared/)).toBeNull();
});

test('a recap tells what is missing from zero, and leaves out what does not exist', async () => {
  await openRecap(() => ({ years: [2026], recap: year() }));
  expect(await page().findByRole('heading', { name: '2026 so far' })).toBeInTheDocument();
  expect(page().queryByLabelText('Year')).toBeNull();
  expect(await row('Workouts')).toHaveTextContent('Workouts 3');
  expect(await row('Time')).toHaveTextContent('2:05:00');
  expect(await row('Swimming')).toHaveTextContent('1 workout · 45:00 · Not available');
  expect(await row('Gym')).toHaveTextContent('2 workouts · 1:20:00');
  expect(await row('Gym')).not.toHaveTextContent('Not available');
  expect(page().getByText('1 activities have no distance and are not in this sum.')).toBeInTheDocument();
  expect(page().getByRole('img')).toHaveAccessibleName(
    'Workouts by month. March: 3 workouts. Highest: 3 workouts.',
  );
  for (const name of ['Records of this year', 'Gym'])
    expect(page().queryByRole('heading', { name })).toBeNull();
  expect(page().queryByText(/^Most workouts/)).toBeNull();
  expect(page().getByText('This recap is made on your phone and is not shared.')).toBeInTheDocument();
});

test('records open the workout, and gym sets without a weight are named', async () => {
  const app = await openRecap(() => ({
    years: [2026],
    recap: year({
      busiestMonth: 3,
      records: [{ kind: 'FASTEST_RUN', sessionId: 'a1', date: '2026-03-05', value: 329.6 }],
      gym: { sets: 2, setsWithoutWeight: 1, liftedG: 1_234_600, exercises: [{ exercise: bench, sets: 2 }] },
    }),
  }));
  expect(await page().findByText('Most workouts: March')).toBeInTheDocument();
  expect(await row('Weight lifted (kg)')).toHaveTextContent('1,235');
  expect(await row('Barbell bench press')).toHaveTextContent('2 sets');
  expect(page().getByText('1 sets have no weight and are not in this sum.')).toBeInTheDocument();
  await tap(/Fastest average pace.*5:30 \/km, Mar 5, 2026/);
  await waitFor(() => expect(app.asked('activity_get')).toEqual([{ id: 'a1' }]));
});

test('another year can be chosen, and one that disappeared gives way to the newest', async () => {
  let years = [2026, 2025];
  const app = await openRecap(({ year: asked }) => {
    if (asked !== null && !years.includes(asked)) return fail('NOT_FOUND');
    const shown = asked ?? 2026;
    return { years, recap: year({ year: shown, soFar: shown === 2026 }) };
  });
  expect(await page().findByLabelText('Year')).toHaveValue('2026');
  await choose('Year', '2025');
  expect(await page().findByRole('heading', { name: '2025' })).toBeInTheDocument();
  years = [2026];
  fitness.changed();
  expect(await page().findByRole('heading', { name: '2026 so far' })).toBeInTheDocument();
  expect(page().queryByLabelText('Year')).toBeNull();
  expect(app.asked('recap_get')).toEqual([{ year: null }, { year: 2025 }, { year: 2025 }, { year: null }]);
});

test('another error is shown and can be tried again', async () => {
  let broken = true;
  await openRecap(() => (broken ? fail('STORAGE') : { years: [2026], recap: year() }));
  expect(await page().findByRole('alert')).toBeInTheDocument();
  broken = false;
  await tap('Try again');
  expect(await page().findByRole('heading', { name: '2026 so far' })).toBeInTheDocument();
});

async function openTraining(training: Partial<Training>) {
  const app = await open('SIGNED_IN', {
    training_get: () => ({ muscles: [], gymWeeks: [], runWeeks: [], bestRuns: [], ...training }),
  });
  await openLink('Progress');
  await tap('Training details');
  await title('Training details');
  expect(await page().findByText(/They are not medical advice/)).toBeInTheDocument();
  return app;
}

test('each part of the training details has its own sentence without data', async () => {
  await openTraining({});
  for (const text of [
    'No sets in the last 4 weeks',
    'No sets in the last 12 weeks',
    'No runs of 1 km or more in the last 12 weeks',
    'Record a run with GPS to see your best times',
  ])
    expect(page().getByText(text)).toBeInTheDocument();
  expect(page().queryByRole('img')).toBeNull();
});

test('training details tell zero from not available', async () => {
  const app = await openTraining({
    muscles: [
      { muscleGroup: 'CHEST', sets: 3 },
      { muscleGroup: 'BACK', sets: 0 },
    ],
    gymWeeks: [
      { weekStart: '2026-05-25', sets: 0, setsWithoutWeight: 0, liftedG: 0 },
      { weekStart: '2026-06-01', sets: 2, setsWithoutWeight: 2, liftedG: null },
      { weekStart: '2026-06-08', sets: 3, setsWithoutWeight: 1, liftedG: 1_000_000 },
    ],
    runWeeks: [{ weekStart: '2026-06-08', runs: 2, distanceM: 15_000, paceSPerKm: 340 }],
    bestRuns: [{ kilometres: 5, activeMs: 1_505_000, sessionId: 'a1', date: '2026-04-01' }],
  });
  expect(await row('Back')).toHaveTextContent('Back 0');
  const chart = page().getByRole('img');
  expect(chart.querySelectorAll('rect')).toHaveLength(2);
  expect(chart).toHaveAccessibleName('Weight lifted (kg). Week of Jun 8: 1,000. Highest: 1,000.');
  const cells = page()
    .getAllByRole('row')
    .slice(1)
    .map((line) => line.textContent?.trim());
  expect(cells).toEqual(['Week of May 250', 'Week of Jun 1Not available', 'Week of Jun 81,000']);
  expect(page().getByText(/3 sets have no weight/)).toBeInTheDocument();
  expect(page().getByText('2 runs · 15 km · 5:40 /km')).toBeInTheDocument();
  await tap(/^5 km: 25:05/);
  await waitFor(() => expect(app.asked('activity_get')).toEqual([{ id: 'a1' }]));
});
