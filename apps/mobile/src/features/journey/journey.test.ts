import { fireEvent, waitFor } from '@testing-library/svelte';
import { afterEach, expect, test, vi } from 'vitest';

import type { JourneyMonth, SocialNotification, WidgetSettings } from '../../lib/ipc';
import { router } from '../../lib/router.svelte';
import { binh, button, closeApp, fail, goBack, open, page, post, tab, tap, title } from '../../test/app';

afterEach(async () => {
  vi.useRealTimers();
  await closeApp();
});

const month = (changes: Partial<JourneyMonth> = {}): JourneyMonth => ({
  month: '2026-12',
  workouts: 3,
  activeMs: 7_500_000,
  distanceM: 12_000,
  withoutDistance: 0,
  milestones: [],
  photos: [],
  ...changes,
});

test('the journey shows months, milestones as sentences and photos, and opens them', async () => {
  const milestones = [
    { kind: 'WORKOUTS_TOTAL' as const, value: 50, date: '2026-12-20', sessionId: 'a1' },
    { kind: 'RUN_DISTANCE' as const, value: 10_000, date: '2026-12-21', sessionId: 'a2' },
  ];
  const photos = [{ postId: 'p1', mediaId: 'm1', width: 8, height: 6, date: '2026-12-20' }];
  const app = await open('SIGNED_IN', {
    journey_get: () => ({ months: [month({ milestones, photos })], nextBefore: null, photosReadAtMs: 0 }),
  });
  await tab('Profile');
  await tap('Journey');
  await title('Journey');
  expect(page().getByText('Only you see this page.')).toBeInTheDocument();
  expect(await page().findByRole('heading', { name: 'December 2026' })).toBeInTheDocument();
  expect(page().getByText('3 workouts · 125 min · 12 km')).toBeInTheDocument();
  expect(page().getByText('50 workouts so far')).toBeInTheDocument();
  expect(page().getByText('First run of 10 km')).toBeInTheDocument();
  expect(app.asked('journey_read_photos')).toHaveLength(1);
  await tap(/^Your photo of/);
  await title('Post');
  expect(app.asked('post_get')).toEqual([{ postId: 'p1' }]);
});

test('offline the journey stays, and says from when its photos are', async () => {
  let photosReadAtMs: number | null = Date.UTC(2026, 11, 20);
  await open('SIGNED_IN', {
    journey_get: () => ({ months: [month()], nextBefore: null, photosReadAtMs }),
    journey_read_photos: () => fail('OFFLINE'),
  });
  await router.push({ name: 'journey' });
  expect(await page().findByText(/^Photos as of .*2026/)).toBeInTheDocument();
  expect(page().getByText(/3 workouts/)).toBeInTheDocument();
  goBack();
  await title('Training');
  photosReadAtMs = null;
  await router.push({ name: 'journey' });
  expect(await page().findByText('Your photos appear here after a connection.')).toBeInTheDocument();
});

test('an empty journey says what will come', async () => {
  await open('SIGNED_IN', { journey_get: () => ({ months: [], nextBefore: null, photosReadAtMs: 0 }) });
  await router.push({ name: 'journey' });
  expect(await page().findByText('Your first workout or photo will appear here.')).toBeInTheDocument();
});

test('the widget shows week and plan only after the person turned them on', async () => {
  let settings: WidgetSettings = { showCompanion: false, showWeek: false, showPlan: false };
  const status = () => ({ settings, canAdd: true, placed: 0 });
  const app = await open('SIGNED_IN', {
    widget_status: status,
    widget_update: (next) => ((settings = next), status()),
  });
  await router.push({ name: 'widget' });
  expect(await page().findByText(/shows only the name of the app/)).toBeInTheDocument();
  expect(page().getByText(/Anyone who looks at your home screen/)).toBeInTheDocument();
  await fireEvent.click(page().getByRole('switch', { name: 'Show this week' }));
  await waitFor(() => expect(page().getByRole('switch', { name: 'Show this week' })).toBeChecked());
  expect(page().getByRole('switch', { name: 'Show the next workout' })).not.toBeChecked();
  expect(app.asked('widget_update')).toEqual([{ showCompanion: false, showWeek: true, showPlan: false }]);
  await tap('Add to home screen');
  await waitFor(() => expect(app.asked('widget_add')).toHaveLength(1));
});

test('a home screen that cannot add the widget gets words instead of a button', async () => {
  const settings = { showCompanion: true, showWeek: true, showPlan: true };
  const app = await open('SIGNED_IN', { widget_status: () => ({ settings, canAdd: false, placed: 0 }) });
  await router.push({ name: 'widget' });
  expect(await page().findByText(/^Press and hold an empty place/)).toBeInTheDocument();
  app.replace({ widget_status: () => ({ settings, canAdd: true, placed: 1 }) });
  document.dispatchEvent(new Event('visibilitychange'));
  expect(await page().findByText('The widget is on your home screen.')).toBeInTheDocument();
  expect(page().queryByRole('button', { name: 'Add to home screen' })).toBeNull();
});

const told = (id: string, changes: Partial<SocialNotification> = {}): SocialNotification => ({
  id,
  kind: 'GROUP_POST',
  actor: binh,
  targetId: 'g1',
  group: { id: 'g1', name: 'Lake runners' },
  title: null,
  createdAtMs: 1_800_000_000_000,
  isNew: false,
  ...changes,
});

test('the bell counts in words, and opening the list marks what was shown as seen', async () => {
  const app = await open('SIGNED_IN', {
    notification_unread: () => ({ count: 2 }),
    notification_list: () => ({
      items: [
        told('n1', { kind: 'EVENT_CHANGED', title: 'Sunday run', targetId: 'e1', isNew: true }),
        told('n2', { createdAtMs: 1 }),
      ],
      nextCursor: null,
    }),
  });
  await tap('Notifications, 2 new');
  await title('Notifications');
  expect(await button(/Time or place of "Sunday run" has changed/)).toHaveTextContent('New');
  expect(await button(/shared a photo in "Lake runners"/)).not.toHaveTextContent('New');
  await waitFor(() => expect(app.asked('notification_seen')).toEqual([{ untilMs: 1_800_000_000_000 }]));
  goBack();
  await title('Training');
  expect(await button('Notifications')).toBeInTheDocument();
});

test('many are "99+", and an error leaves the bell as it was', async () => {
  const app = await open('SIGNED_IN', { notification_unread: () => ({ count: 250 }) });
  expect(await button('Notifications, 99+ new')).toBeInTheDocument();
  app.replace({ notification_unread: () => fail('OFFLINE') });
  // Coming back within a minute asks nothing.
  document.dispatchEvent(new Event('visibilitychange'));
  expect(app.asked('notification_unread')).toHaveLength(1);
  vi.useFakeTimers({ now: Date.now() + 61_000, toFake: ['Date'] });
  document.dispatchEvent(new Event('visibilitychange'));
  await waitFor(() => expect(app.asked('notification_unread')).toHaveLength(2));
  expect(await button('Notifications, 99+ new')).toBeInTheDocument();
});

test('nothing new, and nothing is marked as seen', async () => {
  const app = await open('SIGNED_IN', { notification_list: () => ({ items: [], nextCursor: null }) });
  await tap('Notifications');
  expect(await page().findByText('Nothing new.')).toBeInTheDocument();
  expect(app.asked('notification_seen')).toHaveLength(0);
});

test.each([
  ['FRIEND_REQUEST', /wants to be your friend/, 'Friends'],
  ['POST_COMMENT', /commented on your post/, 'Post'],
  ['GROUP_INVITE', /invites you to/, 'Groups'],
  ['CHALLENGE_NEW', /made the challenge/, 'Challenge'],
  ['EVENT_NEW', /made the event/, 'Event'],
] as const)('%s opens what it is about', async (kind, words, opened) => {
  await open('SIGNED_IN', {
    notification_list: () => ({ items: [told('n1', { kind, title: 'T' })], nextCursor: null }),
    post_get: () => post('p1'),
  });
  await tap('Notifications');
  await title('Notifications');
  await tap(words);
  await title(opened);
});
