import { waitFor } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import { gym } from '../../lib/i18n/gym';
import type { Species } from '../../lib/ipc';
import { closeApp, open, page, tap, title } from '../../test/app';
import { bench, companion, own } from '../../test/fitness';
import { positions } from '../gym/pictures';
import { picture } from './forms';

afterEach(closeApp);

test('the training screen shows the animal, its level and the week', async () => {
  await open('SIGNED_IN');
  const card = await page().findByRole('button', { name: /Baby fox · Level 2/ });
  expect(card).toHaveTextContent('This week: 1 of 2 training days');
  expect(card).not.toHaveTextContent('Has grown');
  await tap(/Baby fox · Level 2/);
  await title('Your companion');
  expect(await page().findByText('2 more good weeks until: Young fox')).toBeInTheDocument();
  expect(page().getByText('From level 13')).toBeInTheDocument();
});

const young = { species: 'FOX', stage: 2, level: 4 } as const;

test('a new form is news until it was looked at', async () => {
  let view = companion({ level: 4, days: 2, form: young, isNew: true });
  const { asked } = await open('SIGNED_IN', {
    companion_get: () => view,
    companion_seen: () => (view = { ...view, isNew: false }),
  });
  const card = await page().findByRole('button', { name: /Young fox · Level 4/ });
  expect(card).toHaveTextContent('Has grown');
  expect(card).toHaveTextContent('This week counts');
  expect(asked('companion_seen')).toEqual([]);
  await tap(/Young fox · Level 4/);
  await title('Your companion');
  await waitFor(() => expect(asked('companion_seen')).toEqual([{ species: 'FOX', stage: 2 }]));
});

test('the color follows the weeks in a row, and the screen explains it', async () => {
  await open('SIGNED_IN', { companion_get: () => companion({ streak: 5, color: 3 }) });
  const card = await page().findByRole('button', { name: /Baby fox · Level 2/ });
  expect(card).toHaveTextContent('5 good weeks in a row');
  expect(card.querySelector('img')?.getAttribute('style')).toContain('--streak-3');
  await tap(/Baby fox · Level 2/);
  await title('Your companion');
  expect(await page().findByText('5 good weeks in a row')).toBeInTheDocument();
  const steps = page().getByText('4 weeks').closest('ol')?.querySelectorAll('li') ?? [];
  expect([...steps].map((step) => step.textContent.trim().replace(/\s+/g, ' '))).toEqual([
    '1 week',
    '2 weeks',
    '4 weeks Now',
    '8 weeks',
    '12 weeks',
  ]);
});

test('without a streak the card does not speak of it', async () => {
  await open('SIGNED_IN');
  const card = await page().findByRole('button', { name: /Baby fox · Level 2/ });
  expect(card).not.toHaveTextContent(/streak|in a row/);
});

test('every animal has its pictures', () => {
  const species: Species[] = ['SQUIRREL', 'FOX', 'RACCOON', 'BEAR', 'WOLF', 'TIGER', 'DRAGON'];
  for (const one of species)
    for (const stage of [1, 2, 3])
      expect(picture({ species: one, stage, level: 1 }), `${one} ${stage}`).toBeTruthy();
});

test('an exercise shows both positions, and the movement can be paused', async () => {
  const history = { exercise: bench, points: [], heaviest: null, mostReps: null };
  await open('SIGNED_IN', { exercise_list: () => [bench, own], exercise_history: () => history });
  await tap(/^Exercises/);
  await title('Exercises');
  await tap(/bench press/i);
  const end = await page().findByRole('img', { name: /end position/ });
  expect(page().getByRole('img', { name: /start position/ })).toBeInTheDocument();
  expect(end).toHaveClass('animate-pose');
  await tap('Pause the movement');
  expect(end).not.toHaveClass('animate-pose');
  await tap('Show the movement');
  expect(end).toHaveClass('animate-pose');
});

test('every built-in exercise has its pictures', () => {
  const names = Object.keys(gym.en).filter((key) => key.startsWith('exercise.'));
  expect(names).toHaveLength(40);
  for (const sex of ['FEMALE', 'MALE', null] as const)
    expect(
      names.filter((key) => !positions(key.replace('exercise.', ''), sex)),
      `${sex}`,
    ).toEqual([]);
});

test('own exercises have no pictures', () => expect(positions(own.name, null)).toBeUndefined());

test('the pictures follow the choice in the personal values', () => {
  expect(positions('push-up', 'FEMALE')).not.toEqual(positions('push-up', 'MALE'));
  // Without a choice both appear, and one exercise always has the same person.
  const names = Object.keys(gym.en)
    .filter((key) => key.startsWith('exercise.'))
    .map((key) => key.replace('exercise.', ''));
  const women = names.filter(
    (name) => positions(name, 'FEMALE') && positions(name, null)?.end === positions(name, 'FEMALE')?.end,
  );
  expect(women.length).toBeGreaterThan(12);
  expect(women.length).toBeLessThan(28);
});
