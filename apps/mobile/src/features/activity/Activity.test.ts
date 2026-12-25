import { screen } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import type { ActiveRun } from '../../lib/ipc';
import { answer, button, closeApp, dialog, fail, open, page, tab, tap } from '../../test/app';

afterEach(closeApp);

const run: ActiveRun = {
  sessionId: 'a',
  state: 'RECORDING',
  startedAtMs: 0,
  activeMs: 65_000,
  distanceM: null,
  paceSPerKm: null,
  hasSignal: false,
  gapMs: 0,
  savedPoints: 0,
};

test('shows the versions and the empty states', async () => {
  await open('SIGNED_IN');
  await tab('Activity');
  expect(await page().findByText('9.8.7')).toBeInTheDocument();
  expect(await page().findByText('No records yet')).toBeInTheDocument();
  expect(await page().findByText('Not available on this phone')).toBeInTheDocument();
});

test('an invalid record shows a message and keeps the screen', async () => {
  await open('SIGNED_IN', { activity_create: () => fail('VALIDATION', ['activeMs', 'outOfRange']) });
  await tab('Activity');
  await tap('Send an invalid record');
  expect(await page().findByRole('alert')).toHaveTextContent('Check the highlighted information.');
  expect(page().getByText('9.8.7')).toBeInTheDocument();
});

test('a run shows a missing distance as not available, not zero', async () => {
  await open('SIGNED_IN', { run_start: () => run });
  await tab('Activity');
  await tap('Start run');
  expect(await page().findByText('1:05')).toBeInTheDocument();
  expect(page().getByText('Not available')).toBeInTheDocument();
  expect(page().getByText('Waiting for GPS')).toBeInTheDocument();
});

test('an interrupted run offers three choices, and asks before it is discarded', async () => {
  const app = await open('SIGNED_IN', {
    run_start: () => ({ ...run, state: 'INTERRUPTED', distanceM: 1500 }),
    run_recover: () => ({ ...run, state: 'COMPLETED' }),
  });
  await tab('Activity');
  await tap('Start run');
  expect(await page().findByText('1.50 km')).toBeInTheDocument();
  expect(await button('Continue run')).toBeInTheDocument();
  await tap('Discard run');
  await dialog();
  await answer('Cancel');
  expect(app.asked('run_recover')).toHaveLength(0);
  await tap('Save what was recorded');
  expect(await page().findByRole('button', { name: 'Start run' })).toBeInTheDocument();
  expect(app.asked('run_recover')).toEqual([{ sessionId: 'a', choice: 'SAVE' }]);
});

test('health data is imported only after permission', async () => {
  const app = await open('SIGNED_IN', {
    health_status: () => ({ availability: 'AVAILABLE', granted: [], lastSyncMs: null }),
    health_request_permissions: () => ({
      availability: 'AVAILABLE',
      granted: ['EXERCISE'],
      lastSyncMs: null,
    }),
    health_sync: () => ({ added: 2, updated: 0, removed: 1, unchanged: 0, skipped: 0 }),
  });
  await tab('Activity');
  const choose = await page().findByRole('button', { name: 'Choose permissions' });
  const purposes = page().getAllByText(/^(Exercise|Distance|Heart rate): /);
  expect(purposes).toHaveLength(3);
  for (const purpose of purposes) {
    expect(purpose.compareDocumentPosition(choose)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  }
  expect(page().queryByText(/Steps/)).toBeNull();
  expect(page().queryByRole('button', { name: 'Import exercise' })).toBeNull();
  await tap('Choose permissions');
  expect(app.asked('health_request_permissions')).toEqual([
    { types: ['EXERCISE', 'DISTANCE', 'HEART_RATE'] },
  ]);
  await tap('Import exercise');
  expect(await screen.findByText('Added 2, updated 0, removed 1')).toBeInTheDocument();
});
