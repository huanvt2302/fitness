import { mockIPC, clearMocks } from '@tauri-apps/api/mocks';
import { afterEach, expect, expectTypeOf, test } from 'vitest';

import { call, CommandError, watchApp, type AppEvent, type AppStatus } from '.';

afterEach(clearMocks);

test('returns the typed result', async () => {
  const status: AppStatus = {
    appVersion: '1.0.0',
    schemaVersion: 1,
    hasPolicy: false,
    session: 'SIGNED_OUT',
  };
  mockIPC((name) => (name === 'app_status' ? status : undefined));
  const result = await call('app_status');
  expect(result).toEqual(status);
  expectTypeOf(result).toEqualTypeOf<AppStatus>();
});

test('sends the request under one name', async () => {
  let received: unknown;
  mockIPC((_, args) => {
    received = args;
    return { items: [], nextCursor: null };
  });
  const request = { fromDate: '2027-01-01', toDate: '2027-01-02', cursor: null };
  await call('activity_list', request);
  expect(received).toEqual({ request });
});

test('keeps a structured error', async () => {
  const detail = { code: 'OFFLINE', messageKey: 'error.offline', retryable: true, fields: [] };
  mockIPC(() => Promise.reject(detail));
  const error = await call('app_status').catch((e: unknown) => e);
  expect(error).toBeInstanceOf(CommandError);
  expect((error as CommandError).detail).toEqual(detail);
});

test('hides an unexpected error', async () => {
  mockIPC(() => Promise.reject('stack trace'));
  const error = (await call('app_status').catch((e: unknown) => e)) as CommandError;
  expect(error.detail.code).toBe('INTERNAL');
});

test('hands on every event of the core', async () => {
  let channel: { id: number } | undefined;
  mockIPC((name, args) => {
    if (name === 'app_watch') channel = (args as { channel: { id: number } }).channel;
    return null;
  });
  const events: AppEvent[] = [];
  await watchApp((event) => events.push(event));
  const { runCallback } = (
    window as unknown as { __TAURI_INTERNALS__: { runCallback: (id: number, data: unknown) => void } }
  ).__TAURI_INTERNALS__;
  runCallback(channel?.id ?? 0, { index: 0, message: 'POSTS_CHANGED' });
  runCallback(channel?.id ?? 0, { index: 1, message: 'SESSION_ENDED' });
  expect(events).toEqual(['POSTS_CHANGED', 'SESSION_ENDED']);
});
