import { fireEvent, screen, waitFor } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import { addDays, moment, today } from '../../lib/dates';
import { groups } from '../../lib/groups.svelte';
import type { ChallengePreview, GroupDetail, GroupView, PendingPost } from '../../lib/ipc';
import { router } from '../../lib/router.svelte';
import {
  an,
  answer,
  binh,
  button,
  challenge,
  closeApp,
  dialog,
  fail,
  goBack,
  group,
  groupEvent,
  later,
  open,
  openFriends,
  page,
  person,
  post,
  tap,
  title,
  type,
  openFeed,
} from '../../test/app';

afterEach(closeApp);

const chi = { ...binh, id: 'chi', username: 'chi.example', displayName: 'Chi Example' };
const online = (changes: Partial<GroupDetail> = {}): GroupView => ({
  group: group(changes),
  savedAtMs: null,
});
const lists = (changes: object = {}) => ({
  lists: { groups: [], invites: [], declined: [], ...changes },
  savedAtMs: null,
});
const card = { id: 'g1', name: 'Lake runners', isOwner: true, memberCount: 2 };
const invite = { id: 'g1', name: 'Lake runners', owner: binh, memberCount: 4, invitedAtMs: 0 };
const member = { isOwner: false, owner: binh };
const preview = (changes: Partial<ChallengePreview> = {}): ChallengePreview => ({
  value: 3,
  leftOutImported: 0,
  withoutDistance: 0,
  isOpen: true,
  ...changes,
});
type Handlers = Parameters<typeof open>[1];

async function openGroup(handlers: Handlers, name: 'group' | 'group-people' = 'group') {
  const app = await open('SIGNED_IN', handlers);
  await router.push({ name, id: 'g1' });
  await title(name === 'group' ? 'Lake runners' : 'People in this group');
  return app;
}
async function openPart(name: 'challenge' | 'event', handlers: Handlers) {
  const app = await open('SIGNED_IN', handlers);
  await router.push({ name, groupId: 'g1', id: name === 'challenge' ? 'c1' : 'e1' });
  await title(name === 'challenge' ? 'Challenge' : 'Event');
  return app;
}

test('an invitation says who will see what before joining, and then opens the group', async () => {
  let joined = false;
  const app = await open('SIGNED_IN', {
    group_list: () => lists(joined ? { groups: [card] } : { invites: [invite] }),
    group_answer: () => ((joined = true), null),
    group_get: () => online(),
  });
  await openFriends();
  await tap(/^Groups\s*1 invitation$/);
  await title('Groups');
  expect(await page().findByText('Owner: Binh Example')).toBeInTheDocument();
  expect(page().getByText('4 people')).toBeInTheDocument();
  expect(page().getByText(/Some may not be your friends/)).toBeInTheDocument();
  await tap('Join');
  await title('Lake runners');
  expect(app.asked('group_answer')).toEqual([{ groupId: 'g1', accept: true }]);
  goBack();
  await title('Groups');
  expect(await button(/Lake runners/)).toHaveTextContent('You are the owner');
});

test('a declined invitation can still be accepted, and the owner is not told', async () => {
  let isDeclined = false;
  const app = await open('SIGNED_IN', {
    group_list: () => lists(isDeclined ? { declined: [invite] } : { invites: [invite] }),
    group_answer: () => ((isDeclined = true), null),
  });
  await router.push({ name: 'groups' });
  await tap('Decline');
  expect(await page().findByText(/The owner is not told/)).toBeInTheDocument();
  expect(page().queryByRole('button', { name: 'Decline' })).toBeNull();
  expect(await button('Join')).toBeInTheDocument();
  expect(app.asked('group_answer')).toEqual([{ groupId: 'g1', accept: false }]);
});

test('an invitation that ended meanwhile gives an error and leaves the list', async () => {
  let ended = false;
  await open('SIGNED_IN', {
    group_list: () => lists(ended ? {} : { invites: [invite] }),
    group_answer: () => ((ended = true), fail('NOT_FOUND')),
  });
  await router.push({ name: 'groups' });
  await tap('Join');
  expect(await page().findByRole('alert')).toHaveTextContent('not available');
  await waitFor(() => expect(page().queryByRole('button', { name: 'Join' })).toBeNull());
  await title('Groups');
});

test('a new group opens, and going back does not show its form again', async () => {
  const app = await open('SIGNED_IN', {
    group_create: ({ name }) => (name.trim() ? group({ name }) : fail('VALIDATION', ['name', 'required'])),
    group_get: () => online(),
  });
  await router.push({ name: 'groups' });
  expect(await page().findByText('You are not in a group yet.')).toBeInTheDocument();
  await tap('New group');
  await title('New group');
  await tap('New group');
  await waitFor(() => expect(page().getByLabelText('Name of the group')).toBeInvalid());
  await type('Name of the group', 'Lake runners');
  await tap('New group');
  await title('Lake runners');
  expect(app.asked('group_create')).toHaveLength(2);
  goBack();
  await title('Groups');
});

test('the group shows a few coming events and open challenges, then all', async () => {
  const past = groupEvent({ id: 'e0', title: 'Last week', startsAtMs: Date.now() - 86_400_000 });
  const coming = [1, 2, 3, 4].map((i) => groupEvent({ id: `e${i}`, title: `Run ${i}` }));
  const old = challenge({ id: 'c0', title: 'Over', startDate: '2026-01-01', endDate: '2026-01-02' });
  await openGroup({ group_get: () => online({ events: [past, ...coming], challenges: [challenge(), old] }) });
  expect(await button(/Run 3/)).toBeInTheDocument();
  expect(page().queryByText('Run 4')).toBeNull();
  expect(page().queryByText('Last week')).toBeNull();
  expect(page().queryByText('Over')).toBeNull();
  expect(page().getByRole('button', { name: /December moves/ })).toHaveTextContent('10 workouts');
  await tap('Show all: Events');
  expect(page().getByText('Run 4')).toBeInTheDocument();
  expect(page().getByText('Last week')).toBeInTheDocument();
  await tap('Show all: Challenges');
  expect(page().getByText('Over')).toBeInTheDocument();
});

test('offline the saved group can be read, and nothing is offered that needs the server', async () => {
  const saved = { ...online({ events: [groupEvent()], challenges: [challenge()] }), savedAtMs: 0 };
  await openGroup({ group_get: () => saved, group_posts: () => fail('OFFLINE') });
  expect(await page().findByText(/You are offline. This was saved on/)).toBeInTheDocument();
  expect(page().getByText('This needs a connection.')).toBeInTheDocument();
  for (const name of ['Share a photo here', 'New event', 'New challenge', 'Actions for the group'])
    expect(page().queryByRole('button', { name })).toBeNull();
  await tap(/Sunday run/);
  await title('Event');
  expect(await page().findByText('Bring water')).toBeInTheDocument();
  expect(page().queryByRole('radio')).toBeNull();
  // One's own plan needs no connection.
  expect(await button('Add to my plan')).toBeInTheDocument();
});

test('leaving asks first, says what happens, and closes the group', async () => {
  const app = await open('SIGNED_IN', { group_get: () => online(member) });
  await router.push({ name: 'groups' });
  await router.push({ name: 'group', id: 'g1' });
  await title('Lake runners');
  await tap('Actions for the group');
  expect((await dialog()).queryByRole('button', { name: 'Delete group' })).toBeNull();
  await answer('Leave group');
  await waitFor(() => expect(screen.getByRole('dialog')).toHaveTextContent(/visible only to you/));
  expect(app.asked('group_leave')).toHaveLength(0);
  await answer('Leave group');
  await title('Groups');
  expect(await screen.findByText('You left the group.')).toBeInTheDocument();
  expect(app.asked('group_leave')).toEqual([{ groupId: 'g1' }]);
});

test('the owner deletes the group instead of leaving it', async () => {
  const app = await openGroup({ group_get: () => online() });
  await tap('Actions for the group');
  expect((await dialog()).queryByRole('button', { name: 'Leave group' })).toBeNull();
  await answer('Delete group');
  await waitFor(() => expect(screen.getByRole('dialog')).toHaveTextContent(/ends for everyone/));
  await answer('Cancel');
  await title('Lake runners');
  expect(app.asked('group_delete')).toHaveLength(0);
});

test('a group that is gone closes every screen about it', async () => {
  const app = await openGroup({ group_get: () => online({ challenges: [challenge()] }) });
  await tap(/December moves/);
  await title('Challenge');
  app.replace({ challenge_take_back: () => fail('NOT_FOUND'), group_get: () => fail('NOT_FOUND') });
  await tap('Delete challenge');
  app.replace({ challenge_delete: () => fail('NOT_FOUND') });
  await answer('Delete challenge');
  expect(await page().findByText('This group is not available any more.')).toBeInTheDocument();
  goBack();
  await waitFor(() => expect(page().queryByText('December moves')).toBeNull());
  expect(page().getByText('This group is not available any more.')).toBeInTheDocument();
});

test('a challenge that was deleted meanwhile leaves the group open', async () => {
  const app = await openGroup({ group_get: () => online({ challenges: [challenge()] }) });
  await tap(/December moves/);
  await title('Challenge');
  app.replace({
    group_get: () => online(),
    challenge_delete: () => fail('NOT_FOUND', ['item', 'gone']),
  });
  await tap('Delete challenge');
  await answer('Delete challenge');
  await waitFor(() =>
    expect(page().getAllByText('This is not in the group any more.').length).toBeGreaterThan(0),
  );
  goBack();
  await title('Lake runners');
  expect(await page().findByText('No open challenges.')).toBeInTheDocument();
});

test('the owner invites friends who are not there yet, and takes an invitation back', async () => {
  let invited: GroupDetail['invited'] = [];
  const friend = { ...person('FRIEND'), user: chi };
  const app = await openGroup(
    {
      group_get: () => online({ invited }),
      friends_list: () => ({ items: [person('FRIEND'), friend], nextCursor: null }),
      group_invite: () => group({ invited: (invited = [friend]) }),
      group_remove: () => group({ invited: (invited = []) }),
    },
    'group-people',
  );
  await tap('Invite');
  await tap('Take back the invitation');
  expect(await button('Invite')).toBeInTheDocument();
  expect(app.asked('group_invite')).toEqual([{ groupId: 'g1', userId: 'chi' }]);
  expect(app.asked('group_remove')).toEqual([{ groupId: 'g1', userId: 'chi' }]);
});

test('handing over asks first, and then the person manages no more', async () => {
  const app = await openGroup(
    { group_get: () => online(), group_hand_over: () => group(member) },
    'group-people',
  );
  await tap('Actions for Binh Example');
  await answer('Make owner');
  await waitFor(() => expect(screen.getByRole('dialog')).toHaveTextContent(/You stay a member/));
  await answer('Make owner');
  await waitFor(() => expect(page().queryByRole('button', { name: /^Actions for/ })).toBeNull());
  expect(app.asked('group_hand_over')).toEqual([{ groupId: 'g1', userId: 'binh' }]);
  expect(page().queryByText('Invite a friend')).toBeNull();
});

test('a member sees the people, but cannot manage them', async () => {
  await openGroup({ group_get: () => online(member) }, 'group-people');
  expect(await page().findByText('Owner')).toBeInTheDocument();
  expect(page().queryByRole('button', { name: /^Actions for/ })).toBeNull();
  expect(page().queryByText('Invite a friend')).toBeNull();
});

test('a number is shown first exactly as the group will see it, and sent only by a tap', async () => {
  let numbers = [{ user: binh, value: 12, sharedAtMs: 0 }];
  let value = 3;
  const app = await openPart('challenge', {
    group_get: () => online({ challenges: [challenge({ numbers })] }),
    challenge_preview: () => preview({ value, leftOutImported: 2 }),
    challenge_share: (request) => {
      numbers = [{ user: an, value: request.value, sharedAtMs: Date.now() }, ...numbers];
      return group({ challenges: [challenge({ numbers })] });
    },
    challenge_take_back: () => {
      numbers = numbers.slice(1);
      return group({ challenges: [challenge({ numbers })] });
    },
  });
  expect(await page().findByText('The group will see only this:')).toBeInTheDocument();
  expect(page().getByText('3 workouts')).toBeInTheDocument();
  expect(page().getByText(/2 workouts from Health Connect are not counted/)).toBeInTheDocument();
  expect(page().getByText(/Everyone in "Lake runners" can see it/)).toBeInTheDocument();
  expect(app.asked('challenge_share')).toHaveLength(0);
  await tap('Share this number');
  expect(await page().findByText('The group sees your current number.')).toBeInTheDocument();
  expect(app.asked('challenge_share')).toEqual([{ groupId: 'g1', challengeId: 'c1', value: 3 }]);

  // Another workout changes nothing for the group until the person shares again.
  value = 4;
  goBack();
  await title('Training');
  await router.push({ name: 'challenge', groupId: 'g1', id: 'c1' });
  expect(await page().findByText(/The group sees 3 workouts now/)).toBeInTheDocument();
  expect(await button('Share the new number')).toBeInTheDocument();
  await tap('Take back');
  expect(await page().findByText('The group will see only this:')).toBeInTheDocument();
  expect(page().queryByRole('button', { name: 'Take back' })).toBeNull();
});

test('when the records changed since the preview, the new number is shown and nothing is sent', async () => {
  let value = 3;
  await openPart('challenge', {
    group_get: () => online({ challenges: [challenge()] }),
    challenge_preview: () => preview({ value }),
    challenge_share: () => ((value = 4), fail('CONFLICT', ['value', 'changed'])),
  });
  await tap('Share this number');
  expect(await page().findByRole('alert')).toHaveTextContent('Your records changed. Check the new number.');
  expect(await page().findByText('4 workouts')).toBeInTheDocument();
  expect(page().getByText('Nobody has shared a number.')).toBeInTheDocument();
});

test('before the first day and after the end no number can be shared, but one can be taken back', async () => {
  const start = addDays(today(), 3);
  let now = challenge({ startDate: start, endDate: addDays(start, 5) });
  await openPart('challenge', {
    group_get: () => online({ challenges: [now] }),
    challenge_preview: () => preview({ isOpen: false }),
  });
  expect(await page().findByText(/^Sharing opens on/)).toBeInTheDocument();
  expect(page().queryByRole('button', { name: 'Share this number' })).toBeNull();
  goBack();
  await title('Training');
  now = challenge({
    startDate: addDays(today(), -20),
    endDate: addDays(today(), -10),
    numbers: [{ user: an, value: 3, sharedAtMs: 0 }],
  });
  await router.push({ name: 'challenge', groupId: 'g1', id: 'c1' });
  expect(await page().findByText('The time for sharing is over.')).toBeInTheDocument();
  expect(await button('Take back')).toBeInTheDocument();
});

test('people are listed as the server sends them, without a place or a comparison', async () => {
  const numbers = [
    { user: an, value: 1, sharedAtMs: 0 },
    { user: binh, value: 12, sharedAtMs: 0 },
  ];
  await openPart('challenge', {
    group_get: () => online({ challenges: [challenge({ numbers })] }),
    challenge_preview: () => preview({ value: 1 }),
  });
  await page().findByText('12 workouts');
  const rows = page().getAllByRole('listitem');
  expect(rows[0]).toHaveTextContent('An Example');
  expect(rows[1]).toHaveTextContent('Binh Example');
  expect(document.body.textContent).not.toMatch(/winner|rank|ahead|first place/i);
});

test('a new challenge in kilometres is sent in metres, and wrong days have their own text', async () => {
  let refuse = true;
  const app = await open('SIGNED_IN', {
    challenge_create: () =>
      refuse ? fail('VALIDATION', ['endDate', 'outOfRange'], ['target', 'outOfRange']) : group(),
  });
  await router.push({ name: 'challenge-new', groupId: 'g1' });
  await title('New challenge');
  await type('Title', 'Far');
  await fireEvent.click(page().getByRole('radio', { name: 'Running distance' }));
  await type('Target: kilometres', '42,5');
  await tap('New challenge');
  expect(await page().findByText('A challenge lasts 1 to 92 days.')).toBeInTheDocument();
  expect(page().getByText(/1 to 2,000 km/)).toBeInTheDocument();
  expect(page().getByLabelText('Title')).toHaveValue('Far');
  refuse = false;
  await tap('New challenge');
  await title('Training');
  expect(app.asked('challenge_create').at(-1)).toEqual({
    groupId: 'g1',
    title: 'Far',
    kind: 'RUN_DISTANCE',
    target: 42_500,
    startDate: today(),
    endDate: addDays(today(), 27),
  });
});

test('an answer to an event can be changed and taken back', async () => {
  let answers = [{ user: binh, answer: 'MAYBE' as const }] as ReturnType<typeof groupEvent>['answers'];
  const app = await openPart('event', {
    group_get: () => online({ events: [groupEvent({ answers })] }),
    event_answer: ({ answer: given }) => {
      answers = [...(given ? [{ user: an, answer: given }] : []), { user: binh, answer: 'MAYBE' }];
      return group({ events: [groupEvent({ answers })] });
    },
  });
  await fireEvent.click(await page().findByRole('radio', { name: 'Going' }));
  expect(await page().findByRole('heading', { name: 'Going (1)' })).toBeInTheDocument();
  await tap('Take back my answer');
  await waitFor(() => expect(page().queryByRole('heading', { name: 'Going (1)' })).toBeNull());
  await waitFor(() => expect(page().getByRole('radio', { name: 'Going' })).not.toBeChecked());
  expect(app.asked('event_answer')).toEqual([
    { groupId: 'g1', eventId: 'e1', answer: 'GOING' },
    { groupId: 'g1', eventId: 'e1', answer: null },
  ]);
});

test('an answer that was not saved is not shown as given', async () => {
  await openPart('event', {
    group_get: () => online({ events: [groupEvent()] }),
    event_answer: () => fail('OFFLINE'),
  });
  await fireEvent.click(await page().findByRole('radio', { name: 'Going' }));
  expect(await page().findByRole('alert')).toHaveTextContent('offline');
  await waitFor(() => expect(page().getByRole('radio', { name: 'Going' })).not.toBeChecked());
});

test('an event fills a plan of one own, with a reminder an hour before', async () => {
  const day = addDays(today(), 2);
  const app = await openPart('event', {
    group_get: () => online({ events: [groupEvent({ startsAtMs: moment(day, '06:30').ms })] }),
    schedule_save: ({ id, ...plan }) => ({ ...plan, id: id ?? 'p1' }),
  });
  await tap('Add to my plan');
  await waitFor(() => expect(page().getByLabelText('Time')).toHaveValue('06:30'));
  await tap('Save');
  await title('Event');
  expect(app.asked('schedule_save')[0]).toMatchObject({
    title: 'Sunday run',
    startDate: day,
    localTime: '06:30',
    reminderMinutesBefore: 60,
  });
});

test('an event that has begun offers neither a plan nor a change', async () => {
  await openPart('event', { group_get: () => online({ events: [groupEvent({ startsAtMs: 0 })] }) });
  expect(await page().findByText('This event has already begun.')).toBeInTheDocument();
  expect(page().queryByRole('button', { name: 'Add to my plan' })).toBeNull();
  expect(page().queryByRole('button', { name: 'Edit event' })).toBeNull();
});

test('editing an event starts with its words and time, and keeps them after an error', async () => {
  const day = addDays(today(), 2);
  const app = await openPart('event', {
    group_get: () => online({ events: [groupEvent({ startsAtMs: moment(day, '06:30').ms })] }),
    event_save: () => fail('VALIDATION', ['startsAt', 'outOfRange']),
  });
  await tap('Edit event');
  await title('Edit event');
  await type('Place', 'At the gate');
  await tap('Save');
  expect(await page().findByText('Choose a time from now to one year ahead.')).toBeInTheDocument();
  expect(page().getByLabelText('Place')).toHaveValue('At the gate');
  expect(app.asked('event_save')).toEqual([
    {
      groupId: 'g1',
      eventId: 'e1',
      title: 'Sunday run',
      place: 'At the gate',
      note: 'Bring water',
      startsAtMs: moment(day, '06:30').ms,
    },
  ]);
});

const draft = { draftId: 'd1', width: 400, height: 300 };
const waiting: PendingPost = {
  postId: 'd1',
  caption: null,
  visibility: 'SELECTED_GROUP',
  state: 'WAITING',
  errorKey: null,
  group: { id: 'g1', name: 'Lake runners' },
};

test('without a group, posting offers no group', async () => {
  await openFeed();
  await tap('Share a photo');
  await page().findByRole('radio', { name: 'Friends' });
  expect(page().queryByRole('radio', { name: 'One of my groups' })).toBeNull();
});

test('a post for a group needs the choice of the group', async () => {
  const app = await openFeed({
    group_list: () => lists({ groups: [card, { ...card, id: 'g2', name: 'Gym' }] }),
    media_pick: () => draft,
    post_publish: () => waiting,
  });
  await tap('Share a photo');
  await tap('Choose a photo');
  await fireEvent.click(await page().findByRole('radio', { name: 'One of my groups' }));
  expect(page().getByRole('radio', { name: 'Gym' })).not.toBeChecked();
  expect(page().getByRole('radio', { name: 'Lake runners' })).not.toBeChecked();
  await tap('Publish');
  expect(await page().findByText('Choose a group.')).toBeInTheDocument();
  expect(app.asked('post_publish')).toHaveLength(0);
  await fireEvent.click(page().getByRole('radio', { name: 'Lake runners' }));
  expect(page().getByText(/Everyone in "Lake runners" will see this post/)).toBeInTheDocument();
  await tap('Publish');
  await title('Feed');
  expect(app.asked('post_publish')).toEqual([
    { draftId: 'd1', caption: '', visibility: 'SELECTED_GROUP', groupId: 'g1' },
  ]);
  expect(await page().findByText('Visible to the group "Lake runners"')).toBeInTheDocument();
});

test('sharing from a group has chosen that group', async () => {
  await openGroup({ group_get: () => online() });
  await tap('Share a photo here');
  await title('Share a photo');
  expect(await page().findByText(/Everyone in "Lake runners" will see this post/)).toBeInTheDocument();
});

const inGroup = {
  author: an,
  visibility: 'SELECTED_GROUP' as const,
  group: { id: 'g1', name: 'Lake runners' },
};

test('a group post can only be for that group or for oneself', async () => {
  const mine = post('p1', inGroup);
  const app = await open('SIGNED_IN', {
    post_get: () => mine,
    post_update: () => ({ ...mine, visibility: 'ONLY_ME' }),
  });
  await router.push({ name: 'edit-post', id: 'p1' });
  await page().findByRole('radio', { name: 'One of my groups' });
  expect(page().getAllByRole('radio')).toHaveLength(2);
  await fireEvent.click(page().getByRole('radio', { name: 'Only me' }));
  await tap('Save');
  await title('Training');
  expect(app.asked('post_update')[0]).toMatchObject({ visibility: 'ONLY_ME' });
});

test('after leaving the group its author can only keep the post to oneself', async () => {
  await open('SIGNED_IN', { post_get: () => post('p1', { ...inGroup, group: null }) });
  await router.push({ name: 'edit-post', id: 'p1' });
  await page().findByRole('radio', { name: 'Only me' });
  expect(page().getAllByRole('radio')).toHaveLength(1);
});

test('blocking names what happens in groups', async () => {
  await open('SIGNED_IN', {
    profile_get: () => ({ ...person('FRIEND'), bio: null, preferredActivities: [] }),
  });
  await router.push({ name: 'person', id: 'binh' });
  await tap('Block');
  expect((await dialog()).getByText(/You leave groups that this person owns/)).toBeInTheDocument();
  await answer('Cancel');
  await tap('Remove friend');
  await waitFor(() =>
    expect(screen.getByRole('dialog')).toHaveTextContent('You may still be in the same groups.'),
  );
});

test('deleting the account names the groups that end, and offers to hand them over', async () => {
  await open('SIGNED_IN', {
    group_list: () => lists({ groups: [card, { ...card, id: 'g2', name: 'Gym', isOwner: false }] }),
    group_get: () => online(),
  });
  await router.push({ name: 'delete', what: 'account' });
  expect(await page().findByText('These groups are deleted for everyone')).toBeInTheDocument();
  expect(page().queryByText('Gym')).toBeNull();
  await tap('Hand over: Lake runners');
  await title('People in this group');
});

test('without a connection the sentence about groups has no names', async () => {
  await open('SIGNED_IN', { group_list: () => fail('OFFLINE') });
  await router.push({ name: 'delete', what: 'account' });
  expect(await page().findByText('Groups that you own are deleted for everyone.')).toBeInTheDocument();
});

test('a late answer about a group does not replace a newer change', async () => {
  const slow = later<GroupView>();
  const app = await openGroup({ group_get: () => online(), group_rename: ({ name }) => group({ name }) });
  await tap('Actions for the group');
  await answer('Change the name');
  await title('Change the name');
  app.replace({ group_get: () => slow.answer });
  const reading = groups.load('g1');
  await type('Name of the group', 'Hill runners');
  await tap('Save');
  await title('Hill runners');
  slow.arrive(online());
  await reading;
  await title('Hill runners');
});

test('the group shows a photo as soon as it is published', async () => {
  let pending = [waiting];
  const app = await openGroup({
    group_get: () => online(),
    post_pending: () => pending,
    group_posts: () => ({ items: pending.length ? [] : [post('d1', inGroup)], nextCursor: null }),
  });
  expect(await page().findByText('No photos yet.')).toBeInTheDocument();
  pending = [];
  app.tell('POSTS_CHANGED');
  expect(await page().findByText('Caption d1')).toBeInTheDocument();
});
