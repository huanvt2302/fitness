import { mockIPC } from '@tauri-apps/api/mocks';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import App from './App.svelte';
import type { AppEvent, SessionState } from './lib/ipc';
import { router } from './lib/router.svelte';
import {
  answer,
  button,
  closeApp,
  dialog,
  fail,
  goBack,
  open,
  openFeed,
  openFriends,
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
    return works
      ? { appVersion: '1', schemaVersion: null, hasPolicy: false, session: 'SIGNED_OUT' }
      : fail('STORAGE');
  });
  render(App);
  const retry = await screen.findByRole('button', { name: 'Try again' });
  works = true;
  await fireEvent.click(retry);
  expect(await screen.findByRole('button', { name: 'Continue with Google' })).toBeInTheDocument();
});

test('back leads from a post to the feed, and from every tab to training', async () => {
  const app = await openFeed({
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

  await openFriends();
  goBack();
  await title('Feed');
  await tab('Profile');
  await title('Profile');
  goBack();
  await title('Training');
});

test('back closes a dialog and keeps the screen', async () => {
  const app = await openFeed({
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
      hasPolicy: false,
      session: ended ? 'SIGNED_OUT' : 'SIGNED_IN',
    }),
    friends_list: () => {
      ended = true;
      return fail('UNAUTHENTICATED');
    },
  });
  await openFriends();
  expect(await button('Continue with Google')).toBeInTheDocument();
  expect(await screen.findByText(/Your session has ended/)).toBeInTheDocument();
  expect(screen.queryByRole('navigation')).toBeNull();
});

test('an account that is being deleted signs the person out', async () => {
  let ended = false;
  await open('SIGNED_IN', {
    app_status: () => ({
      appVersion: '1',
      schemaVersion: null,
      hasPolicy: false,
      session: ended ? 'SIGNED_OUT' : 'SIGNED_IN',
    }),
    feed_list: () => {
      ended = true;
      return fail('CONFLICT', ['account', 'deleting']);
    },
  });
  await tab('Feed');
  expect(await screen.findByText('This account is being deleted.')).toBeInTheDocument();
  expect(await button('Continue with Google')).toBeInTheDocument();
});

/** An open app whose session Rust can change by itself. */
async function openWatched(state: SessionState, handlers: Parameters<typeof open>[1] = {}) {
  let session = state;
  const app = await open(state, {
    app_status: () => ({ appVersion: '1', schemaVersion: null, hasPolicy: false, session }),
    ...handlers,
  });
  return { ...app, change: (next: SessionState) => (session = next) };
}

test.each([
  ['SESSION_ENDED', /Your session has ended/],
  ['ACCOUNT_DELETING', 'This account is being deleted.'],
] as const)('%s leaves the open screen at once and says why', async (event, text) => {
  const app = await openWatched('SIGNED_IN');
  await tab('Profile');
  await tap('Settings');
  await title('Settings');
  app.change('SIGNED_OUT');
  app.tell(event);
  expect(await button('Continue with Google')).toBeInTheDocument();
  expect(await screen.findByText(text)).toBeInTheDocument();
  expect(router.stack).toHaveLength(1);
});

test('the reason Rust gives wins over the guess from a failed command', async () => {
  const app = await openWatched('SIGNED_IN', { friends_list: () => fail('UNAUTHENTICATED') });
  app.change('SIGNED_OUT');
  await openFriends();
  app.tell('ACCOUNT_DELETING');
  expect(await screen.findByText('This account is being deleted.')).toBeInTheDocument();
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(screen.getByText('This account is being deleted.')).toBeInTheDocument();
  expect(screen.queryByText(/Your session has ended/)).toBeNull();
});

test('a session that ends while a screen closes still leaves only the first screen', async () => {
  const app = await openWatched('SIGNED_IN');
  await tab('Profile');
  await tap('Settings');
  await tap(/^Account/);
  await tap('Delete my content');
  await title('Delete my content');
  app.change('SIGNED_OUT');
  void router.back();
  app.tell('SESSION_ENDED');
  expect(await button('Continue with Google')).toBeInTheDocument();
  expect(router.stack).toHaveLength(1);
});

test('a reason that Rust tells before the first screen is shown on it', async () => {
  mockIPC(async (name, args) => {
    if (name === 'app_watch')
      (args as { channel: { onmessage: (event: AppEvent) => void } }).channel.onmessage('SESSION_ENDED');
    if (name === 'app_status')
      return { appVersion: '1', schemaVersion: null, hasPolicy: false, session: 'SIGNED_OUT' };
    return null;
  });
  render(App);
  expect(await screen.findByText(/Your session has ended/)).toBeInTheDocument();
  expect(await button('Continue with Google')).toBeInTheDocument();
});

test('a refused deletion is explained and changes nothing else', async () => {
  const app = await openWatched('SIGNED_IN');
  await openFriends();
  await title('Friends');
  app.tell('DELETION_REFUSED');
  expect(await screen.findByText(/Your account was not deleted/)).toBeInTheDocument();
  await title('Friends');
});

test('a change that Rust reports before the answer to its command counts once', async () => {
  let answered = () => {};
  const app = await openWatched('SIGNED_IN', {
    auth_sign_out: () =>
      new Promise((resolve) => {
        answered = () => resolve(null);
      }),
  });
  await tab('Profile');
  await tap('Settings');
  await tap(/^Account/);
  await tap('Sign out');
  await answer('Sign out');
  await waitFor(() => expect(app.asked('auth_sign_out')).toHaveLength(1));
  app.change('SIGNED_OUT');
  app.tell('SESSION_CHANGED');
  await button('Continue with Google');
  await tap('Terms');
  await title('Terms');
  answered();
  await new Promise((resolve) => setTimeout(resolve, 20));
  await title('Terms');
});

test('the strip behind the clock follows the page when the open keyboard moves it', async () => {
  const view = Object.assign(new EventTarget(), { offsetTop: 0 });
  Object.assign(window, { visualViewport: view });
  try {
    await open('SIGNED_IN');
    const strip = document.querySelector<HTMLElement>('.fixed.top-0');
    view.offsetTop = 250;
    view.dispatchEvent(new Event('scroll'));
    await waitFor(() => expect(strip?.style.transform).toBe('translateY(250px)'));
    view.offsetTop = 0;
    view.dispatchEvent(new Event('resize'));
    await waitFor(() => expect(strip?.style.transform).toBe('translateY(0px)'));
  } finally {
    Reflect.deleteProperty(window, 'visualViewport');
  }
});
