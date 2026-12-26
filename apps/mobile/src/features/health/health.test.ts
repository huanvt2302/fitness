import { fireEvent, screen, waitFor } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import { today } from '../../lib/dates';
import type { ActivityOrigin, HealthStatus } from '../../lib/ipc';
import {
  answer,
  button,
  closeApp,
  dialog,
  fail,
  later,
  open,
  openSetting,
  page,
  tab,
  tap,
  title,
} from '../../test/app';
import { activity, detail, healthStatus } from '../../test/fitness';

afterEach(closeApp);

const ALL = ['EXERCISE', 'DISTANCE', 'HEART_RATE', 'STEPS'] as const;
const connected = (changes: Partial<HealthStatus> = {}) =>
  healthStatus({ link: 'CONNECTED', granted: [...ALL], lastSyncMs: 1_700_000_000_000, ...changes });
const none = { added: 0, updated: 0, removed: 0, unchanged: 0, skipped: 0 };
const missing = (name: string) => expect(page().queryByRole('button', { name })).toBeNull();
const comeBack = () => fireEvent(document, new Event('visibilitychange'));

test('every type has its purpose before the question, and connecting imports', async () => {
  let status = healthStatus();
  const app = await open('SIGNED_IN', {
    health_status: () => status,
    health_request_permissions: () => (status = connected({ lastSyncMs: null })),
    health_sync: () => ({ ...none, added: 2, removed: 1, skipped: 3 }),
  });
  await openSetting('Health Connect');
  const connect = await button('Connect');
  const purposes = page().getAllByText(/^(Exercise|Distance|Heart rate|Steps): /);
  expect(purposes).toHaveLength(4);
  for (const purpose of purposes) {
    expect(purpose.compareDocumentPosition(connect)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  }
  missing('Open Health Connect');
  missing('Disconnect');
  await tap('Connect');
  expect(await page().findByText('Added 2, updated 0, removed 1')).toBeInTheDocument();
  expect(page().getByText('3 could not be read')).toBeInTheDocument();
  expect(app.asked('health_request_permissions')).toEqual([{ types: [...ALL] }]);
  expect(app.asked('health_sync').at(-1)).toEqual({ automatic: false });
});

test('without any permission the way to Health Connect is shown', async () => {
  const app = await open('SIGNED_IN', {
    health_status: () => healthStatus(),
    health_request_permissions: () => healthStatus({ granted: ['DISTANCE'] }),
  });
  await openSetting('Health Connect');
  await tap('Connect');
  expect(await page().findByText(/^Nothing was allowed/)).toBeInTheDocument();
  expect(page().getByText(/Allow Exercise too/)).toBeInTheDocument();
  expect(
    app.asked('health_sync').filter((request) => !(request as { automatic: boolean }).automatic),
  ).toEqual([]);
  await tap('Open Health Connect');
  await waitFor(() => expect(app.asked('health_open')).toHaveLength(1));
});

test('a phone without Health Connect or with an old one says what to do', async () => {
  let status = healthStatus({ availability: 'UNAVAILABLE', importedSessions: 2 });
  await open('SIGNED_IN', {
    health_status: () => status,
    health_open: () => fail('CAPABILITY_UNAVAILABLE', ['healthConnect', 'noStore']),
  });
  await openSetting('Health Connect');
  expect(await page().findByText(/not available on this phone. You can still add/)).toBeInTheDocument();
  missing('Connect');
  // What was imported before can still be deleted.
  expect(await button('Delete imported data')).toBeInTheDocument();
  status = healthStatus({ availability: 'UPDATE_REQUIRED' });
  await comeBack();
  await tap('Get Health Connect');
  expect(await page().findByText(/The store could not be opened/)).toBeInTheDocument();
});

test('sources, steps and what is allowed are shown', async () => {
  await open('SIGNED_IN', {
    health_status: () =>
      connected({
        granted: ['EXERCISE', 'STEPS'],
        lastSyncFailed: true,
        sources: [
          { name: 'Watch App', device: 'Test Watch', deviceKind: 'WATCH', sessions: 1, lastStartedAtMs: 2 },
          { name: 'other.app', device: null, deviceKind: null, sessions: 3, lastStartedAtMs: 1 },
        ],
      }),
    health_steps: () => [{ localDate: today(), steps: 12_345 }],
  });
  await openSetting('Health Connect');
  expect(await page().findByText('Test Watch (Watch) · 1 workout')).toBeInTheDocument();
  expect(page().getByText('3 workouts')).toBeInTheDocument();
  expect(await page().findByText('12,345')).toBeInTheDocument();
  expect(page().getAllByText('Not available')).toHaveLength(6);
  expect(page().getAllByText('Off')).toHaveLength(2);
  expect(page().getByText(/The last import did not finish/)).toBeInTheDocument();
  expect(await button('Allow more')).toBeInTheDocument();
});

test('a withdrawn permission is said, and disconnecting stays possible', async () => {
  await open('SIGNED_IN', {
    health_status: () => healthStatus({ link: 'NEEDS_PERMISSION', importedSessions: 1 }),
  });
  await openSetting('Health Connect');
  expect(await page().findByText('Permission is off. Nothing new is imported.')).toBeInTheDocument();
  for (const name of ['Allow again', 'Open Health Connect', 'Disconnect']) {
    expect(await button(name)).toBeInTheDocument();
  }
  missing('Import now');
});

test('disconnecting asks what happens to the imported data, and deleting asks once more', async () => {
  let status = connected({ importedSessions: 4 });
  const app = await open('SIGNED_IN', {
    health_status: () => status,
    health_disconnect: () => (status = healthStatus()),
  });
  await openSetting('Health Connect');
  await tap('Disconnect');
  await answer('Delete imported data');
  await waitFor(async () =>
    expect((await dialog()).getByText(/^Imported workouts \(4\)/)).toBeInTheDocument(),
  );
  expect(app.asked('health_disconnect')).toEqual([]);
  await answer('Delete imported data');
  expect(await button('Connect')).toBeInTheDocument();
  expect(app.asked('health_disconnect')).toEqual([{ deleteImported: true }]);

  status = connected();
  await comeBack();
  await tap('Disconnect');
  expect((await dialog()).queryByRole('button', { name: 'Delete imported data' })).toBeNull();
  await answer('Keep imported data');
  await waitFor(() => expect(app.asked('health_disconnect').at(-1)).toEqual({ deleteImported: false }));
});

test('opening the app imports quietly, but not while Android asks', async () => {
  const question = later<HealthStatus>();
  const app = await open('SIGNED_IN', {
    health_status: () => healthStatus(),
    health_request_permissions: () => question.answer,
    health_sync: (request) => {
      if (request.automatic) return fail('INTERNAL');
      return none;
    },
  });
  const automatic = () =>
    app.asked('health_sync').filter((request) => (request as { automatic: boolean }).automatic).length;
  await waitFor(() => expect(automatic()).toBe(1));
  await waitFor(async () => {
    await comeBack();
    expect(automatic()).toBeGreaterThan(1);
  });
  const before = automatic();
  // An error of an automatic import is no alert.
  expect(screen.queryByRole('alert')).toBeNull();

  await openSetting('Health Connect');
  await tap('Connect');
  await comeBack();
  expect(automatic()).toBe(before);
  question.arrive(connected());
  await waitFor(() => expect(app.asked('health_sync').at(-1)).toEqual({ automatic: false }));
});

test('a tapped import waits for the one that already runs', async () => {
  const first = later<null>();
  const app = await open('SIGNED_IN', {
    health_status: () => connected(),
    health_sync: (request) => (request.automatic ? first.answer : none),
  });
  await openSetting('Health Connect');
  await tap('Import now');
  expect(app.asked('health_sync')).toEqual([{ automatic: true }]);
  first.arrive(null);
  expect(await page().findByText('Added 0, updated 0, removed 0')).toBeInTheDocument();
  expect(app.asked('health_sync')).toEqual([{ automatic: true }, { automatic: false }]);
});

test('an imported workout tells its origin, and the person decides what counts', async () => {
  const mine = activity({ id: 'mine', title: 'My run', source: 'GPS' });
  const watch = activity({
    id: 'watch',
    title: 'Watch run',
    source: 'HEALTH_CONNECT',
    sourceApp: 'Watch App',
    avgHeartRateBpm: 151,
    supersededBy: 'mine',
  });
  const imported = {
    app: 'Watch App',
    device: 'Test Watch',
    deviceKind: 'WATCH',
    importedAtMs: 1_700_000_000_000,
    removedAtSource: true,
  } as const;
  let shown = watch;
  let origin: ActivityOrigin = { imported, same: [{ activity: mine, merged: true, counted: true }] };
  const app = await open('SIGNED_IN', {
    activity_list: () => ({ items: [shown], nextCursor: null }),
    activity_get: () => detail(shown, { edit: 'NOTES' }),
    activity_origin: () => origin,
    overlap_resolve: () => {
      shown = { ...watch, supersededBy: null };
      return (origin = { imported, same: [{ activity: mine, merged: false, counted: true }] });
    },
  });
  await tab('Training');
  expect(await page().findByText('Not counted twice')).toBeInTheDocument();
  await tap(/Watch run/);
  await title('Watch run');
  expect(await page().findByText('From Watch App, Test Watch (Watch)')).toBeInTheDocument();
  expect(page().getByText(/Deleted in the other app/)).toBeInTheDocument();
  await tap('Count separately: My run, GPS run');
  expect(await button('Count as one: My run, GPS run')).toBeInTheDocument();
  expect(app.asked('overlap_resolve')).toEqual([
    { activityId: 'watch', otherId: 'mine', choice: 'SEPARATE' },
  ]);
  await tap('Delete activity');
  expect((await dialog()).getByText(/It is deleted only here/)).toBeInTheDocument();
});
