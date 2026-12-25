import { mockIPC, clearMocks } from '@tauri-apps/api/mocks';
import { afterEach, expect, expectTypeOf, test } from 'vitest';

import { call, CommandError, type AppStatus } from '.';

afterEach(clearMocks);

test('returns the typed result', async () => {
  const status: AppStatus = { appVersion: '1.0.0', schemaVersion: 1, session: 'SIGNED_OUT' };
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
