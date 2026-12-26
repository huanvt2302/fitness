import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, expect, test, vi } from 'vitest';

import {
  an,
  answer,
  button,
  closeApp,
  dialog,
  fail,
  goBack,
  later,
  open,
  openSetting,
  own,
  page,
  post,
  profile,
  Shared,
  tab,
  tap,
  title,
  type,
} from '../../test/app';
import Avatar from '../../lib/components/Avatar.svelte';
import type { MyProfile, OwnProfile } from '../../lib/ipc';
import { me } from '../../lib/me.svelte';
import { notice } from '../../lib/notice.svelte';

afterEach(closeApp);

async function openPrivacy(handlers: Parameters<typeof open>[1] = {}) {
  const app = await open('SIGNED_IN', handlers);
  await openSetting('Privacy');
  await page().findByRole('switch');
  return app;
}
async function openAccount(handlers: Parameters<typeof open>[1] = {}) {
  const app = await open('SIGNED_IN', handlers);
  await openSetting('Account');
  return app;
}

test('language and theme change at once, also before signing in', async () => {
  const app = await open('SIGNED_OUT');
  await tap('Language and theme');
  await fireEvent.click(await page().findByRole('radio', { name: 'Tiếng Việt' }));
  await title('Ngôn ngữ và giao diện');
  expect(document.documentElement.lang).toBe('vi');
  await fireEvent.click(page().getByRole('radio', { name: 'Tối' }));
  await waitFor(() => expect(document.documentElement.dataset.theme).toBe('dark'));
  expect(app.asked('settings_update')).toEqual([
    { language: 'VI', theme: 'SYSTEM', keepScreenOn: false },
    { language: 'VI', theme: 'DARK', keepScreenOn: false },
  ]);
});

test('no message stays in the old language', async () => {
  await open('SIGNED_IN');
  await openSetting('Language and theme');
  notice.show('Picture saved.');
  expect(await screen.findByText('Picture saved.')).toBeInTheDocument();
  await fireEvent.click(page().getByRole('radio', { name: 'Tiếng Việt' }));
  await title('Ngôn ngữ và giao diện');
  await waitFor(() => expect(screen.queryByText('Picture saved.')).toBeNull());
});

test('a choice that could not be saved goes back', async () => {
  await open('SIGNED_OUT', { settings_update: () => fail('STORAGE') });
  await tap('Language and theme');
  await fireEvent.click(await page().findByRole('radio', { name: 'Dark' }));
  expect(await page().findByRole('alert')).toHaveTextContent('Check free space');
  expect(document.documentElement.dataset.theme).not.toBe('dark');
  const phone = page().getAllByRole('radio', { name: 'Same as the phone' });
  await waitFor(() => phone.forEach((choice) => expect(choice).toBeChecked()));
});

test('privacy choices show what the server confirmed', async () => {
  const app = await openPrivacy({ profile_update: () => fail('OFFLINE') });
  const find = page().getByRole('switch', { name: 'Let people find me' });
  await fireEvent.click(find);
  expect(await page().findByRole('alert')).toHaveTextContent('You are offline');
  expect(find).toHaveAttribute('aria-checked', 'true');
  await fireEvent.click(page().getByRole('radio', { name: 'Friends' }));
  await waitFor(() => expect(page().getByRole('radio', { name: 'Only me' })).toBeChecked());
  app.replace({ profile_update: (changes) => ({ ...profile, searchable: changes.searchable ?? true }) });
  await fireEvent.click(find);
  await waitFor(() => expect(find).toHaveAttribute('aria-checked', 'false'));
  expect(app.asked('profile_update').at(-1)).toEqual({
    wordsRevision: null,
    displayName: null,
    bio: null,
    preferredActivities: null,
    privacyRevision: 1,
    searchable: false,
    defaultVisibility: null,
  });
});

test('the default audience follows what the server says later', async () => {
  const fresh = later<OwnProfile>();
  const app = await open('SIGNED_IN');
  await tab('Profile');
  await page().findByText('@an.example');
  app.replace({ profile_me: () => fresh.answer });
  await openSetting('Privacy');
  expect(await page().findByRole('radio', { name: 'Only me' })).toBeChecked();
  fresh.arrive(own({ defaultVisibility: 'FRIENDS' }));
  await waitFor(() => expect(page().getByRole('radio', { name: 'Friends' })).toBeChecked());
  app.replace({ profile_update: () => profile });
  await fireEvent.click(page().getByRole('radio', { name: 'Only me' }));
  await waitFor(() => expect(app.asked('profile_update')).toHaveLength(1));
  expect(app.asked('profile_update')[0]).toMatchObject({ defaultVisibility: 'ONLY_ME' });
  expect(page().getByRole('radio', { name: 'Only me' })).toBeChecked();
});

test('a profile that was read before a change does not undo it', async () => {
  const old = later<OwnProfile>();
  const app = await open('SIGNED_IN', {
    profile_update: () => ({ ...profile, defaultVisibility: 'CLOSE_FRIENDS' }),
  });
  await tab('Profile');
  await page().findByText('@an.example');
  app.replace({ profile_me: () => old.answer });
  await openSetting('Privacy');
  const close = await page().findByRole('radio', { name: 'Close friends' });
  await fireEvent.click(close);
  await waitFor(() => expect(app.asked('profile_update')).toHaveLength(1));
  old.arrive(own());
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(close).toBeChecked();
});

test('the limits of removing access are named in both languages without a connection', async () => {
  await open('SIGNED_IN', { profile_me: () => fail('OFFLINE') });
  await tab('Profile');
  await openSetting('Privacy');
  for (const text of [
    'screenshots',
    'copies that someone saved',
    /60 seconds/,
    /without a connection.*7 days/,
  ]) {
    expect(await page().findByText(text)).toBeInTheDocument();
  }
  goBack();
  await tap('Language and theme');
  await fireEvent.click(await page().findByRole('radio', { name: 'Tiếng Việt' }));
  goBack();
  await tap('Quyền riêng tư');
  for (const text of ['ảnh chụp màn hình', 'bản sao người khác đã lưu', /60 giây/, /không có mạng.*7 ngày/]) {
    expect(await page().findByText(text)).toBeInTheDocument();
  }
});

test('deleting the account warns about the records on the phone, asks, and signs out', async () => {
  const app = await openAccount({ account_delete: () => true });
  await tap('Delete my account');
  const warning = 'All workouts and health records on this phone are deleted and cannot be recovered.';
  expect(await page().findByText(warning)).toBeInTheDocument();
  await tap('Delete account');
  expect((await dialog()).getByText(warning)).toBeInTheDocument();
  expect(app.asked('account_delete')).toHaveLength(0);
  await answer('Delete account');
  expect(await button('Continue with Google')).toBeInTheDocument();
  expect(await screen.findByText(/Your account is being erased/)).toBeInTheDocument();
  expect(app.asked('account_delete')).toHaveLength(1);
});

test.each([
  ['the sheet of Google was closed', () => false, 'You closed the Google window. Nothing was deleted.'],
  ['another account', () => fail('CONFLICT', ['google', 'otherAccount']), /another Google account/],
  ['a refusal', () => fail('UNAUTHENTICATED', ['account', 'notDeleted']), /Nothing was deleted/],
  ['an unfinished run', () => fail('CONFLICT', ['run', 'unfinished']), /A run is not finished/],
  ['offline', () => fail('OFFLINE'), /You are offline/],
  [
    'a lost answer',
    () => fail('OFFLINE', ['account', 'maybeDeleted']),
    /may have been accepted.*asks again by itself/,
  ],
])('the account stays after %s', async (_, handler, text) => {
  await openAccount({ account_delete: handler });
  await tap('Delete my account');
  await tap('Delete account');
  await answer('Delete account');
  expect(await page().findByText(text)).toBeInTheDocument();
  await title('Delete my account');
});

test('deleting content keeps the account', async () => {
  const app = await openAccount({ account_delete_content: () => true });
  await tap('Delete my content');
  expect(await page().findByText(/Your profile, profile picture, friends/)).toBeInTheDocument();
  await tap('Delete content');
  await answer('Delete content');
  await title('Account');
  expect(await screen.findByText('Your content is deleted.')).toBeInTheDocument();
  expect(app.asked('account_delete_content')).toHaveLength(1);
});

test('a lost answer about content asks the person to try again', async () => {
  await openAccount({ account_delete_content: () => fail('OFFLINE', ['content', 'maybeDeleted']) });
  await tap('Delete my content');
  await tap('Delete content');
  await answer('Delete content');
  expect(await page().findByRole('alert')).toHaveTextContent(/may be deleted already.*Try again/);
  await title('Delete my content');
});

test('content that is deleted after the person left the screen closes nothing else', async () => {
  const done = later<boolean>();
  const app = await openAccount({ account_delete_content: () => done.answer });
  await tap('Delete my content');
  await tap('Delete content');
  await answer('Delete content');
  await waitFor(() => expect(app.asked('account_delete_content')).toHaveLength(1));
  goBack();
  await title('Account');
  done.arrive(true);
  expect(await screen.findByText('Your content is deleted.')).toBeInTheDocument();
  await new Promise((resolve) => setTimeout(resolve, 20));
  await title('Account');
});

test('the profile is edited; an error keeps the text', async () => {
  const app = await open('SIGNED_IN', {
    profile_update: () => fail('VALIDATION', ['displayName', 'required']),
  });
  await tab('Profile');
  await tap('Edit profile');
  await type('Display name', '');
  await type('About you (optional)', 'I like hills');
  await tap('Save');
  const name = await page().findByLabelText('Display name');
  await waitFor(() => expect(name).toHaveAccessibleDescription(/This is needed/));
  expect(page().getByLabelText('About you (optional)')).toHaveValue('I like hills');
  app.replace({ profile_update: (changes) => ({ ...profile, bio: changes.bio }) });
  await type('Display name', 'An Example');
  await fireEvent.click(page().getByRole('checkbox', { name: 'Running' }));
  await tap('Save');
  await title('Profile');
  expect(page().getByText('I like hills')).toBeInTheDocument();
  expect(app.asked('profile_update').at(-1)).toMatchObject({ preferredActivities: ['RUNNING'] });
});

test('one’s own posts show a new name at once', async () => {
  let name = 'An Example';
  await open('SIGNED_IN', {
    post_list: () => ({
      items: [post('p1', { author: { ...an, displayName: name }, visibility: 'ONLY_ME' })],
      nextCursor: null,
    }),
    profile_update: ({ displayName }) => ({ ...profile, displayName: (name = displayName ?? name) }),
  });
  await tab('Profile');
  await page().findByRole('button', { name: 'Actions for the post by An Example' });
  await tap('Edit profile');
  await type('Display name', 'New Name');
  await tap('Save');
  await title('Profile');
  expect(await button('Actions for the post by New Name')).toBeInTheDocument();
});

test('a profile that is saved after the person left the form closes nothing else', async () => {
  const saved = later<MyProfile>();
  const app = await open('SIGNED_IN', { profile_update: () => saved.answer });
  await tab('Profile');
  await tap('Edit profile');
  await type('Display name', 'New Name');
  await tap('Save');
  await waitFor(() => expect(app.asked('profile_update')).toHaveLength(1));
  goBack();
  await title('Profile');
  saved.arrive({ ...profile, displayName: 'New Name' });
  expect(await screen.findByText('Saved')).toBeInTheDocument();
  await new Promise((resolve) => setTimeout(resolve, 20));
  await title('Profile');
});

test('a new profile picture says who can see it, and a failed save keeps the old one', async () => {
  const app = await open('SIGNED_IN', {
    media_pick: () => ({ draftId: 'd1', width: 10, height: 10 }),
    profile_set_avatar: () => fail('OFFLINE'),
  });
  await tab('Profile');
  await tap('Edit profile');
  expect(await page().findByText(/can see this picture/)).toBeInTheDocument();
  await tap('Choose a photo');
  await tap('Save picture');
  expect(await page().findByRole('alert')).toHaveTextContent('You are offline');
  expect(page().getByAltText('The photo you chose')).toBeInTheDocument();
  app.replace({ profile_set_avatar: () => ({ ...profile, avatarVersion: 'v2' }) });
  await tap('Save picture');
  expect(await page().findByAltText('Profile picture')).toHaveAttribute(
    'src',
    'http://media.localhost/avatar/an/v2',
  );
  await tap('Remove picture');
  await answer('Remove picture');
  await waitFor(() => expect(app.asked('profile_set_avatar')).toHaveLength(3));
  expect(app.asked('profile_set_avatar').at(-1)).toEqual({ draftId: null });
});

test.each([
  ['tooLarge', 'This file is too large'],
  ['notUploaded', 'The picture did not arrive'],
])('a refused profile picture is explained: %s', async (reason, text) => {
  await open('SIGNED_IN', {
    media_pick: () => ({ draftId: 'd1', width: 10, height: 10 }),
    profile_set_avatar: () => fail('VALIDATION', ['file', reason]),
  });
  await tab('Profile');
  await tap('Edit profile');
  await tap('Choose a photo');
  await tap('Save picture');
  expect(await page().findByRole('alert')).toHaveTextContent(text);
});

test('of quick choices the last one is saved, also when an earlier one is still on its way', async () => {
  const release: (() => void)[] = [];
  const app = await open('SIGNED_OUT', {
    settings_update: (value) => new Promise((resolve) => release.push(() => resolve(value))),
  });
  await tap('Language and theme');
  await fireEvent.click(await page().findByRole('radio', { name: 'English' }));
  await fireEvent.click(page().getByRole('radio', { name: 'Light' }));
  await fireEvent.click(page().getByRole('radio', { name: 'Dark' }));
  await waitFor(() => expect(release).toHaveLength(1));
  release[0]?.();
  await waitFor(() => expect(release).toHaveLength(2));
  release[1]?.();
  await waitFor(() => expect(document.documentElement.dataset.theme).toBe('dark'));
  expect(page().getByRole('radio', { name: 'Dark' })).toBeChecked();
  expect(app.asked('settings_update')).toEqual([
    { language: 'EN', theme: 'SYSTEM', keepScreenOn: false },
    { language: 'EN', theme: 'DARK', keepScreenOn: false },
  ]);
});

const checked = () =>
  page()
    .getAllByRole<HTMLInputElement>('radio')
    .filter((radio) => radio.checked && /friends|Only me/i.test(radio.labels?.[0]?.textContent ?? ''));

test('a wider default whose answer was lost is shown as the server has it', async () => {
  let real = profile;
  await openPrivacy({
    profile_me: () => own(real),
    profile_update: ({ defaultVisibility }) => {
      real = { ...real, defaultVisibility: defaultVisibility ?? real.defaultVisibility };
      return fail('OFFLINE');
    },
  });
  await fireEvent.click(page().getByRole('radio', { name: 'Friends' }));
  expect(await page().findByRole('alert')).toHaveTextContent('You are offline');
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(page().getByRole('radio', { name: 'Friends' })).toBeChecked();
});

test.each([
  ['only the copy on the phone', () => own({}, 1_700_000_000_000)],
  ['an error', () => fail('INTERNAL')],
])('after a lost answer and %s, no privacy choice is shown as certain', async (_, read) => {
  const app = await openPrivacy();
  app.replace({ profile_update: () => fail('OFFLINE'), profile_me: read });
  await fireEvent.click(page().getByRole('radio', { name: 'Friends' }));
  expect(await page().findByText(/current privacy choices are not known/)).toBeInTheDocument();
  await page().findByRole('alert');
  await waitFor(() => expect(checked()).toHaveLength(0));
  expect(page().queryByRole('switch')).toBeNull();
  expect(page().queryByText(/This was saved on/)).toBeNull();
  // An unknown switch sends nothing.
  await tap('Let people find me');
  expect(app.asked('profile_update')).toHaveLength(1);
  app.replace({ profile_me: () => own({ defaultVisibility: 'FRIENDS', searchable: false }) });
  await tap('Try again');
  await waitFor(() => expect(page().getByRole('radio', { name: 'Friends' })).toBeChecked());
  expect(page().getByRole('switch')).toHaveAttribute('aria-checked', 'false');
  await waitFor(() => expect(page().queryByRole('alert')).toBeNull());
  expect(page().queryByText(/are not known/)).toBeNull();
});

test('while the default is unknown, choosing it again is possible and settles it', async () => {
  const app = await openPrivacy();
  app.replace({ profile_update: () => fail('OFFLINE'), profile_me: () => own({}, 1) });
  await fireEvent.click(page().getByRole('radio', { name: 'Friends' }));
  await page().findByRole('alert');
  app.replace({ profile_update: () => profile });
  await fireEvent.click(page().getByRole('radio', { name: 'Only me' }));
  await waitFor(() => expect(app.asked('profile_update')).toHaveLength(2));
  expect(app.asked('profile_update')[1]).toMatchObject({ defaultVisibility: 'ONLY_ME' });
  await waitFor(() => expect(page().queryByText(/are not known/)).toBeNull());
  expect(page().getByRole('radio', { name: 'Only me' })).toBeChecked();
});

test('a change of something else does not make unknown choices look certain', async () => {
  // Rust has asked, but a lost choice for more people can still arrive.
  await open('SIGNED_IN', {
    profile_me: () => own({}, null, false),
    profile_update: ({ bio }) => ({ ...profile, bio }),
    profile_set_avatar: () => ({ ...profile, avatarVersion: 'v2' }),
  });
  await me.load();
  expect(me.unsure).toBe(true);
  await me.setAvatar('d1');
  expect(me.unsure).toBe(true);
  await me.update({ wordsRevision: 1, bio: 'I like hills' });
  expect(me.unsure).toBe(true);
  expect(me.profile?.bio).toBeNull();
});

test('a refused change does not make the choices unknown', async () => {
  const app = await openPrivacy({ profile_update: () => fail('RATE_LIMITED') });
  const asked = app.asked('profile_me').length;
  await fireEvent.click(page().getByRole('radio', { name: 'Friends' }));
  await page().findByRole('alert');
  await waitFor(() => expect(page().getByRole('radio', { name: 'Only me' })).toBeChecked());
  expect(app.asked('profile_me')).toHaveLength(asked);
});

test('when the choices cannot be read again, the ones from before are not shown as certain', async () => {
  const app = await open('SIGNED_IN');
  await tab('Profile');
  await page().findByText('@an.example');
  app.replace({ profile_me: () => fail('INTERNAL') });
  await openSetting('Privacy');
  expect(await page().findByText(/are not known/)).toBeInTheDocument();
  expect(checked()).toHaveLength(0);
});

test('an older reading of the profile that arrives late does not replace a newer one', async () => {
  const old = later<OwnProfile>();
  const app = await open('SIGNED_IN', { profile_me: () => old.answer });
  await tab('Profile');
  await waitFor(() => expect(app.asked('profile_me')).toHaveLength(1));
  app.replace({ profile_me: () => own({ defaultVisibility: 'FRIENDS' }) });
  await openSetting('Privacy');
  const friends = await page().findByRole('radio', { name: 'Friends' });
  expect(friends).toBeChecked();
  old.arrive(own());
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(friends).toBeChecked();
});

test('two changes whose answers cross end with what the server has', async () => {
  const first = later<MyProfile>();
  const app = await openPrivacy({ profile_update: () => first.answer });
  await fireEvent.click(page().getByRole('switch'));
  await waitFor(() => expect(app.asked('profile_update')).toHaveLength(1));
  const now: Partial<MyProfile> = { searchable: false, defaultVisibility: 'FRIENDS' };
  app.replace({ profile_update: () => ({ ...profile, ...now }), profile_me: () => own(now) });
  // On one visit the second choice waits for the first one. A new visit does not wait.
  goBack();
  await title('Settings');
  goBack();
  await title('Profile');
  await openSetting('Privacy');
  await fireEvent.click(await page().findByRole('radio', { name: 'Friends' }));
  await waitFor(() => expect(app.asked('profile_update')).toHaveLength(2));
  await new Promise((resolve) => setTimeout(resolve, 20));
  // Answered before the second change was made, but it arrives after it.
  first.arrive({ ...profile, searchable: false });
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(page().getByRole('radio', { name: 'Friends' })).toBeChecked();
});

test('the error of an earlier choice does not cover the result of the next one', async () => {
  const app = await openPrivacy({ profile_update: () => fail('RATE_LIMITED') });
  await fireEvent.click(page().getByRole('switch'));
  await page().findByRole('alert');
  app.replace({ profile_update: () => ({ ...profile, defaultVisibility: 'FRIENDS' }) });
  await fireEvent.click(page().getByRole('radio', { name: 'Friends' }));
  await waitFor(() => expect(page().queryByRole('alert')).toBeNull());
  expect(page().getByRole('radio', { name: 'Friends' })).toBeChecked();
});

test('a change that is answered after signing out does not bring the profile back', async () => {
  const late = later<MyProfile>();
  const app = await openPrivacy({ profile_update: () => late.answer });
  await fireEvent.click(page().getByRole('switch'));
  await waitFor(() => expect(app.asked('profile_update')).toHaveLength(1));
  me.reset();
  late.arrive(profile);
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(me.profile).toBeUndefined();
});

const chosen = { draftId: 'd1', width: 10, height: 10 };

async function editProfile(handlers: Parameters<typeof open>[1] = {}) {
  const app = await open('SIGNED_IN', { media_pick: () => chosen, ...handlers });
  await tab('Profile');
  await tap('Edit profile');
  await title('Edit profile');
  return app;
}

test('Save also saves a chosen profile picture', async () => {
  const app = await editProfile({
    profile_update: () => profile,
    profile_set_avatar: () => fail('OFFLINE'),
  });
  await tap('Choose a photo');
  await page().findByAltText('The photo you chose');
  await tap('Save');
  // Without the picture, not everything is saved, so the screen stays.
  expect(await page().findByRole('alert')).toHaveTextContent('You are offline');
  expect(page().getByAltText('The photo you chose')).toBeInTheDocument();
  app.replace({ profile_set_avatar: () => ({ ...profile, avatarVersion: 'v2' }) });
  await tap('Save');
  await title('Profile');
  expect(app.asked('profile_set_avatar')).toEqual([{ draftId: 'd1' }, { draftId: 'd1' }]);
  expect(page().getByAltText('Profile picture')).toHaveAttribute(
    'src',
    'http://media.localhost/avatar/an/v2',
  );
});

test('only changed details are sent, and after a lost answer also those that were changed back', async () => {
  const app = await editProfile({ profile_update: () => fail('OFFLINE') });
  await type('About you (optional)', 'I like hills');
  await tap('Save');
  await page().findByRole('alert');
  await type('About you (optional)', '');
  app.replace({ profile_update: () => profile });
  await tap('Save');
  await title('Profile');
  const rest = {
    wordsRevision: 1,
    displayName: null,
    preferredActivities: null,
    privacyRevision: null,
    searchable: null,
    defaultVisibility: null,
  };
  expect(app.asked('profile_update')).toEqual([
    { ...rest, bio: 'I like hills' },
    { ...rest, bio: '' },
  ]);
});

test('a picture whose saving is not confirmed can be removed', async () => {
  const app = await editProfile({ profile_set_avatar: () => fail('OFFLINE') });
  expect(page().queryByRole('button', { name: 'Remove picture' })).toBeNull();
  app.replace({ profile_me: () => own({}, 1) });
  await tap('Choose a photo');
  await tap('Save picture');
  await page().findByRole('alert');
  await tap('Cancel');
  expect(await button('Remove picture')).toBeInTheDocument();
  expect(page().queryByRole('alert')).toBeNull();
  expect(page().getByText(/not known whether your last change was saved/)).toBeInTheDocument();
});

test('a profile picture is tried again, with the first letter in its place', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  try {
    render(Avatar, { user: { ...an, avatarVersion: 'v1' }, alt: 'Face' });
    expect(screen.queryByText('A')).toBeNull();
    const first = screen.getByAltText('Face');
    await fireEvent.error(first);
    expect(screen.getByText('A')).toBeInTheDocument();
    expect(first).toHaveClass('opacity-0');
    await vi.advanceTimersByTimeAsync(1000);
    const second = screen.getByAltText('Face');
    expect(second).not.toBe(first);
    await fireEvent.load(second);
    expect(screen.queryByText('A')).toBeNull();
    expect(second).not.toHaveClass('opacity-0');
  } finally {
    vi.useRealTimers();
  }
});

/** One's own profile on a server that other phones change too. */
function sharedProfile(changes: Partial<MyProfile> = {}) {
  const shared = new Shared<MyProfile>({ ...profile, ...changes });
  const handlers = {
    profile_me: () => own(shared.now),
    profile_update: shared.change,
  };
  return { shared, handlers };
}
const choose = async (name: string) => fireEvent.click(await page().findByRole('radio', { name }));
const soon = () => new Promise((resolve) => setTimeout(resolve, 20));
async function openCompose() {
  await tab('Feed');
  await title('Feed');
  await tap('Share a photo');
  await page().findByRole('button', { name: /^Who can see it/ });
}

test('an older slow choice that arrives after a newer one changes nothing and is reported', async () => {
  const { shared, handlers } = sharedProfile();
  const slow = later<null>();
  const app = await openPrivacy({
    ...handlers,
    profile_update: (request) => slow.answer.then(() => shared.change(request)),
  });
  await choose('Friends');
  goBack();
  await title('Settings');
  goBack();
  await title('Profile');
  app.replace(handlers);
  await openSetting('Privacy');
  await choose('Friends');
  await choose('Only me');
  await waitFor(() => expect(shared.now.privacyRevision).toBe(3));
  slow.arrive(null);
  expect(await screen.findByText(/An earlier change was not saved/)).toBeInTheDocument();
  expect(shared.now).toMatchObject({ defaultVisibility: 'ONLY_ME', privacyRevision: 3 });
  await waitFor(() => expect(page().getByRole('radio', { name: 'Only me' })).toBeChecked());
});

test('a choice about an outdated profile is not sent again, and the current one is shown', async () => {
  const { shared, handlers } = sharedProfile({ defaultVisibility: 'CLOSE_FRIENDS' });
  const app = await openPrivacy(handlers);
  shared.elsewhere({ defaultVisibility: 'ONLY_ME' });
  await choose('Friends');
  expect(await page().findByRole('alert')).toHaveTextContent(/changed in the meantime/);
  await waitFor(() => expect(page().getByRole('radio', { name: 'Only me' })).toBeChecked());
  await soon();
  expect(app.asked('profile_update')).toHaveLength(1);
  expect(shared.now.defaultVisibility).toBe('ONLY_ME');
  // The person decides about what they see now.
  await choose('Friends');
  await waitFor(() => expect(shared.now.defaultVisibility).toBe('FRIENDS'));
  await waitFor(() => expect(page().queryByRole('alert')).toBeNull());
});

test('two different choices one after the other are both saved', async () => {
  const { shared, handlers } = sharedProfile();
  const slow = later<null>();
  const app = await openPrivacy({
    ...handlers,
    profile_update: (request) => slow.answer.then(() => shared.change(request)),
  });
  await choose('Friends');
  await fireEvent.click(page().getByRole('switch'));
  slow.arrive(null);
  await waitFor(() => expect(page().getByRole('switch')).toHaveAttribute('aria-checked', 'false'));
  expect(shared.now).toMatchObject({ defaultVisibility: 'FRIENDS', searchable: false });
  expect(app.asked('profile_update')).toHaveLength(2);
  expect(page().queryByRole('alert')).toBeNull();
});

test('a new post starts with only me while another default is being saved', async () => {
  const { shared, handlers } = sharedProfile({ defaultVisibility: 'FRIENDS' });
  const slow = [later<null>(), later<null>()];
  let sent = 0;
  await openPrivacy({
    ...handlers,
    profile_update: async (request) => {
      await slow[sent++]?.answer;
      return shared.change(request);
    },
  });
  await choose('Close friends');
  await choose('Only me');
  goBack();
  await title('Settings');
  goBack();
  await title('Profile');
  await openCompose();
  expect(page().getByRole('button', { name: 'Who can see it: Only me' })).toBeInTheDocument();
  goBack();
  await title('Feed');
  // Also when the first of the two choices is saved and the last one is not.
  slow[0]?.arrive(null);
  await waitFor(() => expect(sent).toBe(2));
  await openCompose();
  expect(page().getByRole('button', { name: 'Who can see it: Only me' })).toBeInTheDocument();
  slow[1]?.arrive(null);
  await waitFor(() => expect(shared.now.defaultVisibility).toBe('ONLY_ME'));
});

test('a new post starts with only me when the default is only known from the phone', async () => {
  await open('SIGNED_IN', { profile_me: () => own({ defaultVisibility: 'FRIENDS' }, 1_700_000_000_000) });
  await openCompose();
  expect(page().getByRole('button', { name: 'Who can see it: Only me' })).toBeInTheDocument();
});

test('a choice whose answer is lost after the person left the settings is reported', async () => {
  const slow = later<null>();
  const app = await openPrivacy({ profile_update: () => slow.answer.then(() => fail('OFFLINE')) });
  await choose('Friends');
  await waitFor(() => expect(app.asked('profile_update')).toHaveLength(1));
  goBack();
  await title('Settings');
  goBack();
  await title('Profile');
  slow.arrive(null);
  expect(await screen.findByText(/privacy choice was not confirmed/)).toBeInTheDocument();
});

test('details that another phone changed are shown, and the typed ones stay until they are saved again', async () => {
  const { shared, handlers } = sharedProfile({ bio: 'Old' });
  const app = await editProfile(handlers);
  shared.elsewhere({ displayName: 'Other Name', bio: 'Of the other phone', defaultVisibility: 'FRIENDS' });
  await type('About you (optional)', 'I like hills');
  await tap('Save');
  expect(await page().findByRole('alert')).toHaveTextContent(/changed in the meantime/);
  expect(page().getByText('Saved text about you: “Of the other phone”')).toBeInTheDocument();
  expect(page().getByLabelText('About you (optional)')).toHaveValue('I like hills');
  expect(page().getByLabelText('Display name')).toHaveValue('Other Name');
  await soon();
  expect(app.asked('profile_update')).toHaveLength(1);
  await tap('Save');
  await title('Profile');
  expect(shared.now).toMatchObject({
    displayName: 'Other Name',
    bio: 'I like hills',
    defaultVisibility: 'FRIENDS',
  });
});

test('a new picture does not make the typed details outdated', async () => {
  const { shared, handlers } = sharedProfile();
  await editProfile({
    ...handlers,
    profile_set_avatar: () => (shared.now = { ...shared.now, avatarVersion: 'v2' }),
  });
  await type('About you (optional)', 'I like hills');
  await tap('Choose a photo');
  await tap('Save picture');
  await waitFor(() => expect(shared.now.avatarVersion).toBe('v2'));
  await button('Choose a photo');
  await tap('Save');
  await title('Profile');
  expect(shared.now).toMatchObject({ bio: 'I like hills', wordsRevision: 2 });
});

test('while a choice may still be on its way, nothing is shown as certain and a new post starts with only me', async () => {
  // A page that was opened again. Only Rust knows about the choice.
  const app = await open('SIGNED_IN', {
    profile_me: () => own({ defaultVisibility: 'FRIENDS' }, null, false),
  });
  await openCompose();
  expect(page().getByRole('button', { name: 'Who can see it: Only me' })).toBeInTheDocument();
  goBack();
  await title('Feed');
  await tab('Profile');
  await openSetting('Privacy');
  expect(await page().findByText(/current privacy choices are not known/)).toBeInTheDocument();
  expect(checked()).toHaveLength(0);
  app.replace({ profile_me: () => own({ defaultVisibility: 'FRIENDS' }) });
  await tap('Try again');
  await waitFor(() => expect(page().getByRole('radio', { name: 'Friends' })).toBeChecked());
});

test('a new name does not cancel a slow choice of a smaller audience', async () => {
  const { shared, handlers } = sharedProfile({ defaultVisibility: 'FRIENDS' });
  const slow = later<null>();
  const app = await openPrivacy({
    ...handlers,
    profile_update: (request) => slow.answer.then(() => shared.change(request)),
  });
  await choose('Only me');
  await waitFor(() => expect(app.asked('profile_update')).toHaveLength(1));
  goBack();
  await title('Settings');
  goBack();
  await title('Profile');
  app.replace(handlers);
  await tap('Edit profile');
  await type('Display name', 'New Name');
  await tap('Save');
  await title('Profile');
  expect(shared.now).toMatchObject({ displayName: 'New Name', defaultVisibility: 'FRIENDS' });
  slow.arrive(null);
  await waitFor(() => expect(shared.now.defaultVisibility).toBe('ONLY_ME'));
  await soon();
  expect(screen.queryByText(/An earlier change was not saved/)).toBeNull();
  expect(me.startAudience).toBe('ONLY_ME');
});

test('a quick correction to only me counts, whatever became of the wider choice before it', async () => {
  const { shared, handlers } = sharedProfile();
  const slow = later<null>();
  const app = await openPrivacy({
    ...handlers,
    profile_update: async (request) => {
      await slow.answer;
      const now = shared.change(request);
      return app.asked('profile_update').length === 1 ? fail('OFFLINE') : now;
    },
  });
  await choose('Friends');
  await choose('Only me');
  slow.arrive(null);
  await waitFor(() => expect(app.asked('profile_update')).toHaveLength(2));
  await waitFor(() => expect(shared.now.defaultVisibility).toBe('ONLY_ME'));
  await waitFor(() => expect(page().getByRole('radio', { name: 'Only me' })).toBeChecked());
  expect(page().queryByRole('alert')).toBeNull();
});

test('settings that are opened again show no old value while a choice is still being saved', async () => {
  const slow = later<MyProfile>();
  const app = await openPrivacy({ profile_update: () => slow.answer });
  await fireEvent.click(page().getByRole('radio', { name: 'Friends' }));
  goBack();
  await title('Settings');
  goBack();
  await title('Profile');
  await openSetting('Privacy');
  expect(await page().findByRole('radio', { name: 'Only me' })).not.toBeChecked();
  const saved: MyProfile = { ...profile, defaultVisibility: 'FRIENDS', privacyRevision: 2 };
  app.replace({ profile_me: () => own(saved) });
  slow.arrive(saved);
  await waitFor(() => expect(page().getByRole('radio', { name: 'Friends' })).toBeChecked());
});

test('nothing can be typed while the words are being saved', async () => {
  const slow = later<MyProfile>();
  await open('SIGNED_IN', { profile_update: () => slow.answer });
  await tab('Profile');
  await tap('Edit profile');
  const bio = await page().findByLabelText('About you (optional)');
  await type('About you (optional)', 'Runner');
  await tap('Save');
  await waitFor(() => expect(bio).toHaveAttribute('readonly'));
  slow.arrive({ ...profile, bio: 'Runner' });
  await title('Profile');
});
