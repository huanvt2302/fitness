import { mockIPC } from '@tauri-apps/api/mocks';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import App from './App.svelte';
import {
  answer,
  button,
  closeApp,
  dialog,
  fail,
  goBack,
  open,
  page,
  post,
  tab,
  tap,
  title,
} from './test/app';

afterEach(closeApp);

test('a failed start can be tried again', async () => {
  let works = false;
  mockIPC(async (name) => {
    if (name !== 'app_status') return null;
    return works ? { appVersion: '1', schemaVersion: null, session: 'SIGNED_OUT' } : fail('STORAGE');
  });
  render(App);
  const retry = await screen.findByRole('button', { name: 'Try again' });
  works = true;
  await fireEvent.click(retry);
  expect(await screen.findByRole('button', { name: 'Continue with Google' })).toBeInTheDocument();
});

test('back leads from a post to the feed, and from every tab to the feed', async () => {
  const app = await open('SIGNED_IN', {
    feed_list: () => ({ items: [post('p1')], nextCursor: null, savedAtMs: null }),
  });
  await tap('0 comments');
  await title('Post');
  expect(page().getByRole('heading', { level: 1 })).toHaveFocus();
  goBack();
  await title('Feed');
  const comments = page().getByRole('button', { name: '0 comments' });
  await waitFor(() => expect(comments).toHaveFocus());
  expect(app.asked('feed_list')).toHaveLength(1);

  await tab('Friends');
  await title('Friends');
  await tab('Profile');
  await title('Profile');
  goBack();
  await title('Feed');
});

test('back closes a dialog and keeps the screen', async () => {
  const app = await open('SIGNED_IN', {
    feed_list: () => ({ items: [post('p1', { visibility: 'ONLY_ME' })], nextCursor: null, savedAtMs: null }),
  });
  await tap('Actions for the post by Binh Example');
  await answer('Delete');
  await dialog();
  goBack();
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  await title('Feed');
  expect(app.asked('post_delete')).toHaveLength(0);
});

test('a session that ended by itself opens the welcome screen and says why', async () => {
  let ended = false;
  await open('SIGNED_IN', {
    app_status: () => ({
      appVersion: '1',
      schemaVersion: null,
      session: ended ? 'SIGNED_OUT' : 'SIGNED_IN',
    }),
    friends_list: () => {
      ended = true;
      return fail('UNAUTHENTICATED');
    },
  });
  await tab('Friends');
  expect(await button('Continue with Google')).toBeInTheDocument();
  expect(await screen.findByText(/Your session has ended/)).toBeInTheDocument();
  expect(screen.queryByRole('navigation')).toBeNull();
});

test('an account that is being deleted signs the person out', async () => {
  let ended = false;
  await open('SIGNED_IN', {
    app_status: () => ({ appVersion: '1', schemaVersion: null, session: ended ? 'SIGNED_OUT' : 'SIGNED_IN' }),
    feed_list: () => {
      ended = true;
      return fail('CONFLICT', ['account', 'deleting']);
    },
  });
  expect(await screen.findByText('This account is being deleted.')).toBeInTheDocument();
  expect(await button('Continue with Google')).toBeInTheDocument();
});
