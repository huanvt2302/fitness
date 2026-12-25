import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import App from './App.svelte';
import type { ActiveRun, IpcError } from './lib/ipc';

afterEach(() => {
  cleanup();
  clearMocks();
});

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

const failure = (code: IpcError['code'], messageKey: string, retryable: boolean): IpcError => ({
  code,
  messageKey,
  retryable,
  fields: [],
});

type Handler = (args: Record<string, unknown>) => unknown;

function core(overrides: Record<string, Handler> = {}) {
  const handlers: Record<string, Handler> = {
    app_status: () => ({ appVersion: '9.8.7', schemaVersion: 3, session: 'SIGNED_OUT' }),
    activity_list: () => ({ items: [], nextCursor: null }),
    health_status: () => ({ availability: 'UNAVAILABLE', granted: [], lastSyncMs: null }),
    run_watch: () => null,
    ...overrides,
  };
  mockIPC((name, args) => handlers[name]?.(args as Record<string, unknown>));
}

test('shows the version from the core', async () => {
  core();
  render(App);
  expect(await screen.findByText('9.8.7')).toBeInTheDocument();
  expect(await screen.findByText('No records yet')).toBeInTheDocument();
  expect(await screen.findByText('Not available on this phone')).toBeInTheDocument();
});

test('an invalid request shows a message and keeps the screen', async () => {
  core({ activity_create: () => Promise.reject(failure('VALIDATION', 'error.validation', false)) });
  render(App);
  await fireEvent.click(await screen.findByText('Send an invalid record'));
  expect(await screen.findByRole('alert')).toHaveTextContent('Check the highlighted information.');
  expect(screen.getByText('9.8.7')).toBeInTheDocument();
});

test('a failed start can be tried again', async () => {
  core({ app_status: () => Promise.reject(failure('STORAGE', 'error.storage', true)) });
  render(App);
  const retry = await screen.findByText('Try again');
  core();
  await fireEvent.click(retry);
  expect(await screen.findByText('9.8.7')).toBeInTheDocument();
  expect(screen.queryByRole('alert')).toBeNull();
});

test('a run shows a missing distance as not available, not zero', async () => {
  core({ run_start: () => run });
  render(App);
  await fireEvent.click(await screen.findByText('Start run'));
  expect(await screen.findByText('1:05')).toBeInTheDocument();
  expect(screen.getByText('Not available')).toBeInTheDocument();
  expect(screen.getByText('Waiting for GPS')).toBeInTheDocument();
});

test('an interrupted run offers three choices', async () => {
  let choice: unknown;
  core({
    run_start: () => ({ ...run, state: 'INTERRUPTED', distanceM: 1500 }),
    run_recover: (args) => {
      choice = args.request;
      return { ...run, state: 'COMPLETED' };
    },
  });
  render(App);
  await fireEvent.click(await screen.findByText('Start run'));
  expect(await screen.findByText('1.50 km')).toBeInTheDocument();
  expect(screen.getByText('Continue run')).toBeInTheDocument();
  expect(screen.getByText('Discard run')).toBeInTheDocument();
  await fireEvent.click(screen.getByText('Save what was recorded'));
  expect(await screen.findByText('Start run')).toBeInTheDocument();
  expect(choice).toEqual({ sessionId: 'a', choice: 'SAVE' });
});

test('health data is imported only after permission', async () => {
  core({
    health_status: () => ({ availability: 'AVAILABLE', granted: [], lastSyncMs: null }),
    health_request_permissions: () => ({
      availability: 'AVAILABLE',
      granted: ['EXERCISE'],
      lastSyncMs: null,
    }),
    health_sync: () => ({ added: 2, updated: 0, removed: 1, unchanged: 0, skipped: 0 }),
  });
  render(App);
  const choose = await screen.findByText('Choose permissions');
  expect(screen.queryByText('Import exercise')).toBeNull();
  await fireEvent.click(choose);
  await fireEvent.click(await screen.findByText('Import exercise'));
  expect(await screen.findByText('Added 2, updated 0, removed 1')).toBeInTheDocument();
});
