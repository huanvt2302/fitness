import { fireEvent, screen, waitFor } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';

import {
  answer,
  button,
  closeApp,
  dialog,
  fail,
  goBack,
  open,
  page,
  profile,
  tab,
  tap,
  title,
  type,
} from '../../test/app';

afterEach(closeApp);

const google = 'Continue with Google';

test('there is one way to sign in, and no field to fill in', async () => {
  await open('SIGNED_OUT');
  expect(await button(google)).toBeInTheDocument();
  expect(page().queryByRole('textbox')).toBeNull();
  expect(document.querySelector('input')).toBeNull();
});

test('a new person comes to the new-profile screen', async () => {
  await open('SIGNED_OUT', { auth_sign_in_google: () => 'NEEDS_PROFILE' });
  await tap(google);
  await title('Create your profile');
});

test('closing the sheet of Google changes nothing', async () => {
  const app = await open('SIGNED_OUT', { auth_sign_in_google: () => null });
  await tap(google);
  await waitFor(() => expect(app.asked('auth_sign_in_google')).toHaveLength(1));
  expect(await button(google)).not.toHaveAttribute('aria-disabled');
  expect(screen.queryByRole('alert')).toBeNull();
});

test('repeated taps start one sign-in', async () => {
  let finish: (state: 'SIGNED_IN') => void = () => {};
  const app = await open('SIGNED_OUT', {
    auth_sign_in_google: () => new Promise((resolve) => (finish = resolve)),
  });
  const action = await button(google);
  for (let i = 0; i < 10; i++) await fireEvent.click(action);
  expect(action).toHaveAttribute('aria-disabled', 'true');
  finish('SIGNED_IN');
  await title('Training');
  expect(app.asked('auth_sign_in_google')).toHaveLength(1);
});

test.each([
  [
    'no Google on the phone',
    () => fail('CAPABILITY_UNAVAILABLE', ['google', 'unavailable']),
    /Add a Google account/,
  ],
  [
    'a build without addresses',
    () => fail('CAPABILITY_UNAVAILABLE', ['signIn', 'notConfigured']),
    /not set up/,
  ],
  ['offline', () => fail('OFFLINE'), /You are offline/],
  [
    'an account being deleted',
    () => fail('CONFLICT', ['account', 'deleting']),
    'This account is being deleted.',
  ],
  ['a refused token', () => fail('UNAUTHENTICATED'), /did not work/],
  ['too many attempts', () => fail('RATE_LIMITED'), /Wait a moment/],
])('sign-in explains: %s', async (_, handler, text) => {
  await open('SIGNED_OUT', { auth_sign_in_google: handler });
  await tap(google);
  expect(await page().findByRole('alert')).toHaveTextContent(text);
  expect(await button(google)).toBeInTheDocument();
});

test('a wrong profile shows each error at its field and keeps the values', async () => {
  const app = await open('NEEDS_PROFILE', {
    profile_create: () =>
      fail('VALIDATION', ['username', 'taken'], ['birthDate', 'tooYoung'], ['acceptsTerms', 'required']),
  });
  await type('Username', 'an.example');
  await type('Display name', 'An Example');
  await tap('Create profile');
  const username = await page().findByLabelText('Username');
  await waitFor(() => expect(username).toHaveFocus());
  expect(username).toHaveAccessibleDescription(/already in use/);
  expect(username).toBeInvalid();
  expect(username).toHaveValue('an.example');
  expect(page().getByLabelText('Date of birth')).toHaveAccessibleDescription(/18 or older/);
  expect(page().getByRole('checkbox')).toHaveAccessibleDescription('Accept the terms to continue.');
  expect(page().getByLabelText('Display name')).toBeValid();
  expect(app.asked('profile_create')).toEqual([
    { username: 'an.example', displayName: 'An Example', birthDate: '', acceptsTerms: false },
  ]);
});

test('a username that is in use asks for a correction, not for a refresh', async () => {
  await open('NEEDS_PROFILE', { profile_create: () => fail('CONFLICT', ['username', 'taken']) });
  await tap('Create profile');
  expect(await page().findByRole('alert')).toHaveTextContent('Check the highlighted information.');
});

test('the terms can be read before they are accepted, and the form is kept', async () => {
  await open('NEEDS_PROFILE', { profile_create: () => profile });
  await type('Username', 'an.example');
  await tap('Read the terms');
  await title('Terms');
  expect(page().getByText(/This is a draft/)).toBeInTheDocument();
  goBack();
  await title('Create your profile');
  expect(page().getByLabelText('Username')).toHaveValue('an.example');
  await tap('Create profile');
  await title('Training');
});

test('a person without a profile can delete the account', async () => {
  const app = await open('NEEDS_PROFILE', { account_delete: () => true });
  await type('Username', 'an.example');
  await tap('Delete my account');
  await title('Delete my account');
  goBack();
  await title('Create your profile');
  expect(page().getByLabelText('Username')).toHaveValue('an.example');
  await tap('Delete my account');
  await tap('Delete account');
  await answer('Delete account');
  expect(await button(google)).toBeInTheDocument();
  expect(app.asked('account_delete')).toHaveLength(1);
});

test('the unfinished run of another account is explained without naming a tab', async () => {
  await open('SIGNED_OUT', { auth_sign_in_google: () => fail('CONFLICT', ['run', 'unfinished']) });
  await tap(google);
  const alert = await page().findByRole('alert');
  expect(alert).toHaveTextContent(/A run of another account is not finished. Sign in with that account/);
  expect(alert).not.toHaveTextContent(/Activity tab/);
});

test('the sign-in screen and the terms say what the server stores from Google', async () => {
  await open('SIGNED_OUT');
  const stored = /email address, name and picture address/;
  expect(await page().findByText(stored)).toBeInTheDocument();
  await tap('Terms');
  await title('Terms');
  expect(page().getByText(stored)).toHaveTextContent(/IP address/);
});

test('signing out names the unsent posts and what stays', async () => {
  const waiting = {
    caption: null,
    visibility: 'ONLY_ME',
    state: 'WAITING',
    errorKey: null,
    group: null,
  } as const;
  const app = await open('SIGNED_IN', {
    post_pending: () => [
      { ...waiting, postId: '1' },
      { ...waiting, postId: '2' },
    ],
  });
  await tab('Profile');
  await tap('Settings');
  await tap(/^Account/);
  await tap('Sign out');
  const question = await dialog();
  expect(question.getByText('2 posts have not been sent yet. They will be deleted.')).toBeInTheDocument();
  expect(question.getByText(/Your workouts stay on this phone/)).toBeInTheDocument();
  await answer('Cancel');
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(app.asked('auth_sign_out')).toHaveLength(0);
  await tap('Sign out');
  await answer('Sign out');
  expect(await button(google)).toBeInTheDocument();
  expect(app.asked('auth_sign_out')).toHaveLength(1);
});

test('an unfinished run stops the sign-out with a reason', async () => {
  await open('NEEDS_PROFILE', { auth_sign_out: () => fail('CONFLICT', ['run', 'unfinished']) });
  await tap('Use another account');
  await answer('Sign out');
  expect(await page().findByRole('alert')).toHaveTextContent('A run is not finished.');
  await title('Create your profile');
});
