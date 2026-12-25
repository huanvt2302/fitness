import { fireEvent, screen, waitFor } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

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
  page,
  post,
  profile,
  tab,
  tap,
  title,
  type,
} from '../../test/app';
import type { MyProfile, OwnProfile } from '../../lib/ipc';
import { notice } from '../../lib/notice.svelte';

afterEach(closeApp);

async function openSettings(handlers: Parameters<typeof open>[1] = {}) {
  const app = await open('SIGNED_IN', handlers);
  await tab('Profile');
  await tap('Settings');
  await title('Settings');
  await page().findByRole('switch');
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
    { language: 'VI', theme: 'SYSTEM' },
    { language: 'VI', theme: 'DARK' },
  ]);
});

test('no message stays in the old language', async () => {
  await openSettings();
  notice.show('Picture saved.');
  expect(await screen.findByText('Picture saved.')).toBeInTheDocument();
  await fireEvent.click(page().getByRole('radio', { name: 'Tiếng Việt' }));
  await title('Cài đặt');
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
  const app = await openSettings({ profile_update: () => fail('OFFLINE') });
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
    displayName: null,
    bio: null,
    preferredActivities: null,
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
  await tap('Settings');
  expect(await page().findByRole('radio', { name: 'Only me' })).toBeChecked();
  fresh.arrive({ profile: { ...profile, defaultVisibility: 'FRIENDS' }, savedAtMs: null });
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
  await tap('Settings');
  const close = await page().findByRole('radio', { name: 'Close friends' });
  await fireEvent.click(close);
  await waitFor(() => expect(app.asked('profile_update')).toHaveLength(1));
  old.arrive({ profile, savedAtMs: null });
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(close).toBeChecked();
});

test('the limits of removing access are named in both languages without a connection', async () => {
  await open('SIGNED_IN', { profile_me: () => fail('OFFLINE') });
  await tab('Profile');
  await tap('Settings');
  for (const text of [
    'screenshots',
    'copies that someone saved',
    /60 seconds/,
    /without a connection.*7 days/,
  ]) {
    expect(await page().findByText(text)).toBeInTheDocument();
  }
  await fireEvent.click(page().getByRole('radio', { name: 'Tiếng Việt' }));
  for (const text of ['ảnh chụp màn hình', 'bản sao người khác đã lưu', /60 giây/, /không có mạng.*7 ngày/]) {
    expect(await page().findByText(text)).toBeInTheDocument();
  }
});

test('deleting the account warns about the records on the phone, asks, and signs out', async () => {
  const app = await openSettings({ account_delete: () => true });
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
  await openSettings({ account_delete: handler });
  await tap('Delete my account');
  await tap('Delete account');
  await answer('Delete account');
  expect(await page().findByText(text)).toBeInTheDocument();
  await title('Delete my account');
});

test('deleting content keeps the account', async () => {
  const app = await openSettings({ account_delete_content: () => true });
  await tap('Delete my content');
  expect(await page().findByText(/Your profile, profile picture, friends/)).toBeInTheDocument();
  await tap('Delete content');
  await answer('Delete content');
  await title('Settings');
  expect(await screen.findByText('Your content is deleted.')).toBeInTheDocument();
  expect(app.asked('account_delete_content')).toHaveLength(1);
});

test('a lost answer about content asks the person to try again', async () => {
  await openSettings({ account_delete_content: () => fail('OFFLINE', ['content', 'maybeDeleted']) });
  await tap('Delete my content');
  await tap('Delete content');
  await answer('Delete content');
  expect(await page().findByRole('alert')).toHaveTextContent(/may be deleted already.*Try again/);
  await title('Delete my content');
});

test('content that is deleted after the person left the screen closes nothing else', async () => {
  const done = later<boolean>();
  const app = await openSettings({ account_delete_content: () => done.answer });
  await tap('Delete my content');
  await tap('Delete content');
  await answer('Delete content');
  await waitFor(() => expect(app.asked('account_delete_content')).toHaveLength(1));
  goBack();
  await title('Settings');
  done.arrive(true);
  expect(await screen.findByText('Your content is deleted.')).toBeInTheDocument();
  await new Promise((resolve) => setTimeout(resolve, 20));
  await title('Settings');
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
  ['tooLarge', 'This picture is too large'],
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
    { language: 'EN', theme: 'SYSTEM' },
    { language: 'EN', theme: 'DARK' },
  ]);
});
