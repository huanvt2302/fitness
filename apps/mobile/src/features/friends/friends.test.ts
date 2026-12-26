import { fireEvent, screen, waitFor } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import type { PeopleFilter, Person, UserProfile } from '../../lib/ipc';
import { notice } from '../../lib/notice.svelte';
import {
  answer,
  binh,
  button,
  closeApp,
  dialog,
  fail,
  goBack,
  later,
  open,
  openFeed,
  openFriends,
  page,
  person,
  post,
  tab,
  tap,
  title,
  type,
} from '../../test/app';

afterEach(closeApp);

const only = (wanted: PeopleFilter, found: Person) => (request: { filter: PeopleFilter }) => ({
  items: request.filter === wanted ? [found] : [],
  nextCursor: null,
});
const details = (found: Person): UserProfile => ({ ...found, bio: null, preferredActivities: [] });
const row = /Binh Example @binh.example/;

test('empty lists say so, and offline is not shown as "no friends"', async () => {
  const app = await open('SIGNED_IN');
  await openFriends();
  expect(await page().findByText('No new requests.')).toBeInTheDocument();
  expect(await page().findByText(/No friends yet/)).toBeInTheDocument();
  app.replace({ friends_list: () => fail('OFFLINE') });
  await tap('Sent requests');
  expect(await page().findByRole('alert')).toHaveTextContent('You are offline');
  expect(page().queryByText('You have not sent any requests.')).toBeNull();
  app.replace({ friends_list: () => ({ items: [], nextCursor: null }) });
  await tap('Try again');
  expect(await page().findByText('You have not sent any requests.')).toBeInTheDocument();
});

test('a request is accepted once and the lists are read again', async () => {
  let friend = false;
  const app = await open('SIGNED_IN', {
    friends_list: ({ filter }) =>
      friend
        ? only('FRIENDS', person('FRIEND'))({ filter })
        : only('RECEIVED', person('REQUEST_RECEIVED'))({ filter }),
    friends_respond: () => {
      friend = true;
      return { kind: 'FRIEND', isCloseFriend: false };
    },
  });
  await openFriends();
  const accept = await button('Accept');
  await Promise.all([fireEvent.click(accept), fireEvent.click(accept)]);
  expect(await screen.findByText('You and Binh Example are now friends.')).toBeInTheDocument();
  await waitFor(() => expect(page().queryByRole('button', { name: 'Accept' })).toBeNull());
  expect(app.asked('friends_respond')).toEqual([{ userId: 'binh', accept: true }]);
});

test('a request that was cancelled meanwhile is reported and leaves the list', async () => {
  let there = true;
  await open('SIGNED_IN', {
    friends_list: (request) =>
      there ? only('RECEIVED', person('REQUEST_RECEIVED'))(request) : { items: [], nextCursor: null },
    friends_respond: () => {
      there = false;
      return fail('NOT_FOUND');
    },
  });
  await openFriends();
  await tap('Accept');
  expect(await page().findByRole('alert')).toHaveTextContent('This item is not available.');
  await waitFor(() => expect(page().queryByRole('button', { name: 'Accept' })).toBeNull());
});

test('search shows the reason at the field, then the people', async () => {
  const app = await open('SIGNED_IN', { friends_search: () => fail('VALIDATION', ['query', 'tooShort']) });
  await openFriends();
  await tap('Find people');
  await type('Username', 'bi');
  expect(app.asked('friends_search')).toHaveLength(0);
  await tap('Search');
  const field = await page().findByLabelText('Username');
  await waitFor(() => expect(field).toHaveAccessibleDescription(/at least 3 characters/));
  app.replace({ friends_search: () => [] });
  await tap('Search');
  expect(await page().findByText(/Nobody found/)).toBeInTheDocument();
  app.replace({ friends_search: () => [person('NONE')] });
  await tap('Search');
  expect(await page().findByRole('button', { name: row })).toHaveTextContent('Not friends');
});

async function openPerson(found: Person, handlers: Parameters<typeof open>[1] = {}) {
  const app = await open('SIGNED_IN', {
    friends_list: only('FRIENDS', found),
    profile_get: () => details(found),
    ...handlers,
  });
  await openFriends();
  await tap(row);
  await title('Binh Example');
  return app;
}

test.each([
  ['NONE', ['Ask to be friends', 'Block', 'Report']],
  ['REQUEST_SENT', ['Cancel request', 'Block', 'Report']],
  ['REQUEST_RECEIVED', ['Accept', 'Decline', 'Block', 'Report']],
  ['FRIEND', ['Remove friend', 'Block', 'Report']],
  ['BLOCKED', ['Unblock', 'Report']],
  ['MYSELF', []],
] as const)('a person offers only valid actions: %s', async (kind, names) => {
  await openPerson(person(kind));
  await waitFor(() =>
    expect(
      page()
        .getAllByRole('button')
        .map((item) => item.textContent.trim())
        .filter(Boolean),
    ).toEqual(names),
  );
});

test('a stranger sees that more details are for friends, not that there are none', async () => {
  const app = await openPerson(person('NONE'));
  expect(await page().findByText('More details and posts are only for friends.')).toBeInTheDocument();
  expect(app.asked('post_list')).toHaveLength(0);
});

test('removing a friend asks first; cancelling changes nothing', async () => {
  const app = await openPerson(person('FRIEND'), {
    friends_remove: () => ({ kind: 'NONE', isCloseFriend: false }),
  });
  await tap('Remove friend');
  await dialog();
  await answer('Cancel');
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(app.asked('friends_remove')).toHaveLength(0);
  app.replace({ profile_get: () => details(person('NONE')) });
  await tap('Remove friend');
  await answer('Remove friend');
  expect(await button('Ask to be friends')).toBeInTheDocument();
});

test('after a block the screen shows it without asking the server for the hidden profile', async () => {
  const app = await openPerson(person('FRIEND'), {
    friends_set_blocked: ({ on }) => ({ kind: on ? 'BLOCKED' : 'NONE', isCloseFriend: false }),
  });
  await tap('Block');
  await answer('Block');
  expect(await page().findByText('Blocked by you')).toBeInTheDocument();
  expect(app.asked('profile_get')).toHaveLength(1);
  await tap('Unblock');
  expect((await dialog()).getByText(/The friendship does not come back by itself/)).toBeInTheDocument();
  await answer('Unblock');
  await waitFor(() => expect(app.asked('friends_set_blocked')).toHaveLength(2));
});

test('the close-friend switch moves only after the server has confirmed', async () => {
  const app = await openPerson(person('FRIEND'), { friends_set_close: () => fail('OFFLINE') });
  const close = await page().findByRole('switch', { name: 'Close friend' });
  await fireEvent.click(close);
  expect(await page().findByRole('alert')).toHaveTextContent('You are offline');
  expect(close).toHaveAttribute('aria-checked', 'false');
  app.replace({
    friends_set_close: ({ on }) => ({ kind: 'FRIEND', isCloseFriend: on }),
    profile_get: () => details(person('FRIEND', true)),
  });
  await fireEvent.click(close);
  await waitFor(() => expect(close).toHaveAttribute('aria-checked', 'true'));
});

test('a person who is not available gives one plain answer', async () => {
  await open('SIGNED_IN', {
    friends_list: only('FRIENDS', person('FRIEND')),
    profile_get: () => fail('NOT_FOUND'),
  });
  await openFriends();
  await tap(row);
  expect(await page().findByRole('alert')).toHaveTextContent('This item is not available.');
  expect(page().queryByRole('button', { name: 'Block' })).toBeNull();
});

test('a code is shown with its rules, and too many codes are explained', async () => {
  const app = await open('SIGNED_IN', {
    invite_create: () => ({ code: 'ABCDEFGHJK', expiresAtMs: 1_700_000_000_000 }),
  });
  await openFriends();
  await tap('Friend codes');
  expect(await page().findByText(/A code works once/)).toBeInTheDocument();
  await tap('Create a code');
  expect(await page().findByText('ABCDEFGHJK')).toBeInTheDocument();
  expect(page().getByText('A B C D E F G H J K')).toBeInTheDocument();
  app.replace({ invite_create: () => fail('CONFLICT', ['code', 'limit']) });
  await tap('Create a code');
  expect(await page().findByRole('alert')).toHaveTextContent('You already have 10 open codes.');
  await tap('Cancel all my codes');
  await answer('Cancel all my codes');
  await waitFor(() => expect(page().queryByText('ABCDEFGHJK')).toBeNull());
  expect(app.asked('invite_cancel_all')).toHaveLength(1);
});

test('a code that cannot be used is reported at the field; a good one opens the friend', async () => {
  const app = await open('SIGNED_IN', { invite_accept: () => fail('NOT_FOUND') });
  await openFriends();
  await tap('Friend codes');
  await type('Code', 'abcde-fghjk');
  await tap('Become friends');
  const field = await page().findByLabelText('Code');
  await waitFor(() => expect(field).toHaveAccessibleDescription(/This code cannot be used/));
  expect(field).toHaveValue('abcde-fghjk');
  app.replace({
    invite_accept: () => details(person('FRIEND')),
    profile_get: () => details(person('FRIEND')),
  });
  await tap('Become friends');
  await title('Binh Example');
  expect(app.asked('profile_get')).toEqual([{ userId: 'binh' }]);
});

test('a code that is answered after the person left opens nothing', async () => {
  const used = later<UserProfile>();
  const app = await open('SIGNED_IN', { invite_accept: () => used.answer });
  await openFriends();
  await tap('Friend codes');
  await type('Code', 'abcde-fghjk');
  await tap('Become friends');
  await waitFor(() => expect(app.asked('invite_accept')).toHaveLength(1));
  goBack();
  await title('Friends');
  goBack();
  await title('Feed');
  used.arrive(details(person('FRIEND')));
  expect(await screen.findByText('You and Binh Example are now friends.')).toBeInTheDocument();
  await title('Feed');
  expect(screen.getByRole('navigation')).toBeInTheDocument();
});

test.each([
  ['Block', 'friends_set_blocked', 'BLOCKED'],
  ['Remove friend', 'friends_remove', 'NONE'],
] as const)('%s also closes the post that is open below', async (name, command, kind) => {
  let friends = true;
  await openFeed({
    feed_list: () => ({ items: friends ? [post('p1')] : [], nextCursor: null, savedAtMs: null }),
    post_get: () => (friends ? post('p1') : fail('NOT_FOUND')),
    profile_get: () => details(person(friends ? 'FRIEND' : 'NONE')),
    [command]: () => {
      friends = false;
      return { kind, isCloseFriend: false };
    },
  });
  await tap('0 comments');
  await title('Post');
  await tap(/^Binh Example/);
  await title('Binh Example');
  await tap(name);
  await answer(name);
  await waitFor(() => expect(page().queryByRole('button', { name: 'Remove friend' })).toBeNull());
  goBack();
  await title('Post');
  expect(await page().findByRole('alert')).toHaveTextContent('This post is not available.');
  expect(page().queryByText('Caption p1')).toBeNull();
  expect(page().queryByText('Comments')).toBeNull();
  goBack();
  await title('Feed');
  expect(page().queryByText('Caption p1')).toBeNull();
});

test('after a refused change the person is shown as the server knows them', async () => {
  const app = await openPerson(person('REQUEST_RECEIVED'), { friends_respond: () => fail('NOT_FOUND') });
  app.replace({ profile_get: () => details(person('NONE')) });
  await tap('Accept');
  expect(await button('Ask to be friends')).toBeInTheDocument();
  expect(page().queryByRole('button', { name: 'Accept' })).toBeNull();
  expect(page().getByRole('alert')).toHaveTextContent('This item is not available.');
});

test('a block whose answer was lost does not leave the person shown as a friend', async () => {
  const app = await openPerson(person('FRIEND'), {
    post_list: () => ({ items: [post('p1')], nextCursor: null }),
    friends_set_blocked: () => fail('OFFLINE'),
  });
  await page().findByText('Caption p1');
  app.replace({ profile_get: () => fail('NOT_FOUND') });
  await tap('Block');
  await answer('Block');
  await waitFor(() => expect(page().getByRole('alert')).toHaveTextContent('This item is not available.'));
  expect(page().queryByText('Friends')).toBeNull();
  expect(page().queryByText('Caption p1')).toBeNull();
  expect(page().queryByRole('button', { name: 'Remove friend' })).toBeNull();
});

test('a blocked person can be reported from the list', async () => {
  await open('SIGNED_IN', { friends_list: only('BLOCKED', person('BLOCKED')) });
  await tab('Profile');
  await tap('Settings');
  await tap('Privacy');
  await tap('Blocked people');
  await tap('Report');
  await title('Report');
  expect(page().getByRole('button', { name: 'Send report' })).toBeInTheDocument();
});

test('blocked people are listed without a picture and unblocked after a question', async () => {
  const blocked = { ...person('BLOCKED'), user: { ...binh, avatarVersion: 'v1' } };
  let there = true;
  await open('SIGNED_IN', {
    friends_list: (request) => (there ? only('BLOCKED', blocked)(request) : { items: [], nextCursor: null }),
    friends_set_blocked: () => {
      there = false;
      return { kind: 'NONE', isCloseFriend: false };
    },
  });
  await tab('Profile');
  await tap('Settings');
  await tap('Privacy');
  await tap('Blocked people');
  expect(await page().findByText('Binh Example')).toBeInTheDocument();
  expect(document.querySelector('[data-current] img')).toBeNull();
  await tap('Unblock');
  await answer('Unblock');
  expect(await page().findByText('You have not blocked anyone.')).toBeInTheDocument();
});

test('a new change removes the message about the one before', async () => {
  const friend = details(person('FRIEND'));
  await open('SIGNED_IN', {
    friends_list: only('FRIENDS', person('FRIEND')),
    profile_get: () => friend,
    friends_set_blocked: () => ({ kind: 'BLOCKED', isCloseFriend: false }),
  });
  await openFriends();
  await tap(/Binh Example/);
  await title('Binh Example');
  notice.show('You and Binh Example are now friends.');
  await tap('Block');
  await fireEvent.click((await dialog()).getByRole('button', { name: 'Block' }));
  await button('Unblock');
  expect(screen.queryByText('You and Binh Example are now friends.')).toBeNull();
});

test('a close friend whose answer was lost is not shown as before while nobody knows', async () => {
  const app = await openPerson(person('FRIEND'), { friends_set_close: () => fail('OFFLINE') });
  await page().findByRole('switch', { name: 'Close friend' });
  app.replace({ profile_get: () => fail('OFFLINE') });
  await fireEvent.click(page().getByRole('switch'));
  expect(await page().findByText('It is not known whether your last change was saved.')).toBeInTheDocument();
  expect(page().queryByRole('switch')).toBeNull();
  expect(page().queryByRole('button', { name: 'Remove friend' })).toBeNull();
  expect(page().getByRole('button', { name: 'Block' })).toBeInTheDocument();
  app.replace({ profile_get: () => details(person('FRIEND', true)) });
  await tap('Try again');
  await waitFor(() => expect(page().getByRole('switch')).toHaveAttribute('aria-checked', 'true'));
  expect(page().getByRole('button', { name: 'Remove friend' })).toBeInTheDocument();
});

test('a person who was read before a block does not come back as a friend', async () => {
  const app = await openPerson(person('FRIEND'), { friends_set_close: () => fail('OFFLINE') });
  await page().findByRole('switch', { name: 'Close friend' });
  app.replace({ profile_get: () => fail('OFFLINE') });
  await fireEvent.click(page().getByRole('switch'));
  await button('Try again');
  const old = later<UserProfile>();
  app.replace({
    profile_get: () => old.answer,
    friends_set_blocked: () => ({ kind: 'BLOCKED', isCloseFriend: false }),
  });
  await tap('Try again');
  await tap('Block');
  await answer('Block');
  expect(await page().findByText('Blocked by you')).toBeInTheDocument();
  old.arrive(details(person('FRIEND')));
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(page().getByText('Blocked by you')).toBeInTheDocument();
});

test('a list that could not be read again after a change says that it may be old', async () => {
  const app = await open('SIGNED_IN', {
    friends_list: only('CLOSE_FRIENDS', person('FRIEND', true)),
    friends_set_close: () => fail('OFFLINE'),
  });
  await openFriends();
  await tap('Close friends');
  await button('Take off the list');
  app.replace({ friends_list: () => fail('OFFLINE') });
  await tap('Take off the list');
  expect(await page().findByText(/may be out of date/)).toBeInTheDocument();
});

test('an older search that arrives late does not replace a newer one', async () => {
  const old = later<Person[]>();
  const app = await open('SIGNED_IN', {
    friends_search: () => [person('NONE')],
    profile_get: () => details(person('NONE')),
    friends_request: () => ({ kind: 'REQUEST_SENT', isCloseFriend: false }),
  });
  await openFriends();
  await tap('Find people');
  await type('Username', 'binh');
  await tap('Search');
  await tap(row);
  app.replace({ friends_search: () => old.answer });
  await tap('Ask to be friends');
  await waitFor(() => expect(app.asked('friends_search')).toHaveLength(2));
  goBack();
  await title('Find people');
  app.replace({ friends_search: () => [] });
  await type('Username', 'other');
  await tap('Search');
  await page().findByText(/Nobody found/);
  old.arrive([person('REQUEST_SENT')]);
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(page().getByText(/Nobody found/)).toBeInTheDocument();
});
