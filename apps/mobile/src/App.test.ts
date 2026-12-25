import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import App from './App.svelte';

afterEach(() => {
  cleanup();
  clearMocks();
});

const status = { appVersion: '9.8.7', schemaVersion: 3, session: 'SIGNED_OUT' };
const empty = { items: [], nextCursor: null };

test('shows the version from the core', async () => {
  mockIPC((name) => (name === 'app_status' ? status : empty));
  render(App);
  expect(await screen.findByText('9.8.7')).toBeInTheDocument();
  expect(await screen.findByText('No records yet')).toBeInTheDocument();
});

test('an invalid request shows a message and keeps the screen', async () => {
  mockIPC((name) => {
    if (name === 'app_status') return status;
    if (name === 'activity_list') return empty;
    return Promise.reject({
      code: 'VALIDATION',
      messageKey: 'error.validation',
      retryable: false,
      fields: [{ field: 'activeMs', reason: 'outOfRange' }],
    });
  });
  render(App);
  await fireEvent.click(await screen.findByText('Send an invalid record'));
  expect(await screen.findByRole('alert')).toHaveTextContent('Check the highlighted information.');
  expect(screen.getByText('9.8.7')).toBeInTheDocument();
});

test('a retryable failure can be tried again', async () => {
  let failing = true;
  mockIPC((name) => {
    if (failing)
      return Promise.reject({
        code: 'STORAGE',
        messageKey: 'error.storage',
        retryable: true,
        fields: [],
      });
    return name === 'app_status' ? status : empty;
  });
  render(App);
  const retry = await screen.findByText('Try again');
  failing = false;
  await fireEvent.click(retry);
  expect(await screen.findByText('9.8.7')).toBeInTheDocument();
  expect(screen.queryByRole('alert')).toBeNull();
});
