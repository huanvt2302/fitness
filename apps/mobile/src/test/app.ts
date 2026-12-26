import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { expect } from 'vitest';

import App from '../App.svelte';
import { useLanguage } from '../lib/i18n';
import type {
  ActiveRun,
  AppEvent,
  Challenge,
  Commands,
  ErrorCode,
  FieldError,
  GroupDetail,
  GroupEvent,
  IpcError,
  MyProfile,
  OwnProfile,
  Person,
  Post,
  RelationshipKind,
  SessionState,
  UserCard,
} from '../lib/ipc';
import { addDays, today } from '../lib/dates';
import { me } from '../lib/me.svelte';
import { notice } from '../lib/notice.svelte';
import { posts } from '../lib/posts.svelte';
import { groups } from '../lib/groups.svelte';
import { notifications } from '../lib/notifications.svelte';
import {
  coachView,
  companion,
  healthStatus,
  personalView,
  programs,
  suggestion,
  workoutReview,
} from './fitness';
import { run } from '../lib/run.svelte';
import { settings } from '../lib/settings.svelte';
import { session } from '../lib/session.svelte';

const card = (id: string, displayName: string): UserCard => ({
  id,
  username: `${id}.example`,
  displayName,
  avatarVersion: null,
});

export const an = card('an', 'An Example');
export const binh = card('binh', 'Binh Example');

export const profile: MyProfile = {
  ...an,
  bio: null,
  preferredActivities: [],
  searchable: true,
  defaultVisibility: 'ONLY_ME',
  wordsRevision: 1,
  privacyRevision: 1,
};

/** `savedAtMs`: only the copy on the phone. `privacyKnown`: false while Rust waits for the end of a choice. */
export const own = (
  changes: Partial<MyProfile> = {},
  savedAtMs: number | null = null,
  privacyKnown = true,
): OwnProfile => ({ profile: { ...profile, ...changes }, savedAtMs, privacyKnown });

export const post = (id: string, changes: Partial<Post> = {}): Post => ({
  id,
  author: binh,
  caption: `Caption ${id}`,
  visibility: null,
  // Only the author receives these.
  wordsRevision: changes.visibility ? 1 : null,
  privacyRevision: changes.visibility ? 1 : null,
  media: [{ mediaId: `${id}-media`, width: 800, height: 600 }],
  publishedAtMs: 1_700_000_000_000,
  reactions: [],
  myReaction: null,
  commentCount: 0,
  group: null,
  ...changes,
});

export const person = (kind: RelationshipKind, isCloseFriend = false): Person => ({
  user: binh,
  relationship: { kind, isCloseFriend },
});

/** A group that An owns, with Binh in it. */
export const group = (changes: Partial<GroupDetail> = {}): GroupDetail => ({
  id: 'g1',
  name: 'Lake runners',
  owner: an,
  isOwner: true,
  members: [{ user: an, relationship: { kind: 'MYSELF', isCloseFriend: false } }, person('FRIEND')],
  invited: [],
  challenges: [],
  events: [],
  ...changes,
});

export const challenge = (changes: Partial<Challenge> = {}): Challenge => ({
  id: 'c1',
  creator: an,
  title: 'December moves',
  kind: 'WORKOUTS',
  target: 10,
  startDate: addDays(today(), -5),
  endDate: addDays(today(), 5),
  numbers: [],
  canDelete: true,
  ...changes,
});

export const groupEvent = (changes: Partial<GroupEvent> = {}): GroupEvent => ({
  id: 'e1',
  creator: an,
  title: 'Sunday run',
  place: 'At the lake',
  note: 'Bring water',
  startsAtMs: Date.now() + 86_400_000,
  answers: [],
  canChange: true,
  canDelete: true,
  ...changes,
});

const RETRYABLE: ErrorCode[] = ['OFFLINE', 'RATE_LIMITED', 'STORAGE', 'INTERNAL'];
const camel = (code: ErrorCode) => code.toLowerCase().replace(/_(\w)/g, (_, c: string) => c.toUpperCase());

/** The error Rust sends, thrown by a mocked command. */
export function fail(code: ErrorCode, ...fields: [field: string, reason: string][]): never {
  const detail: IpcError = {
    code,
    messageKey: `error.${camel(code)}`,
    retryable: RETRYABLE.includes(code),
    fields: fields.map(([field, reason]): FieldError => ({ field, reason })),
  };
  throw detail;
}

const AUDIENCES: unknown[] = ['ONLY_ME', 'CLOSE_FRIENDS', 'FRIENDS'];
const PRIVACY = ['searchable', 'visibility', 'defaultVisibility'];
type Revisions = { wordsRevision: number | null; privacyRevision: number | null };

/**
 * Something that several phones change, as Rust and the server handle it: words need their current revision, and an
 * audience only to become wider. A refused request succeeds when everything is as asked already, and an audience in it
 * that is not wider always counts.
 */
export class Shared<T extends Revisions> {
  constructor(public now: T) {}

  change = (request: Revisions): T => {
    const asked = Object.entries(request).filter(
      ([key, value]) => key in this.now && !key.endsWith('Revision') && value !== null,
    );
    const now = this.now as Record<string, unknown>;
    const width = (value: unknown) => Math.max(AUDIENCES.indexOf(value), Number(value === true));
    const words = asked.filter(([key]) => !PRIVACY.includes(key));
    const privacy = asked.filter(([key]) => PRIVACY.includes(key));
    const wider = privacy.filter(([key, value]) => width(value) > width(now[key]));
    const refused: [string, string][] = [];
    if (words.length && request.wordsRevision !== now.wordsRevision)
      refused.push(['wordsRevision', 'outdated']);
    if (wider.length && request.privacyRevision !== now.privacyRevision)
      refused.push(['privacyRevision', 'outdated']);
    if (!refused.length) {
      if (words.length) this.words(words);
      if (privacy.length) this.privacy(privacy);
      return this.now;
    }
    const kept = privacy.filter(([key, value]) => width(value) <= width(now[key]));
    if (kept.length) this.privacy(kept);
    const current = this.now as Record<string, unknown>;
    if (asked.every(([key, value]) => String(current[key]) === String(value))) return this.now;
    return fail('CONFLICT', ...refused);
  };

  /** Another phone always knows the current state. */
  elsewhere = (values: Partial<T>) => {
    this.change({
      ...values,
      wordsRevision: this.now.wordsRevision,
      privacyRevision: this.now.privacyRevision,
    });
  };

  private words = (values: [string, unknown][]) =>
    void (this.now = {
      ...this.now,
      ...Object.fromEntries(values),
      wordsRevision: (this.now.wordsRevision ?? 0) + 1,
    });

  private privacy = (values: [string, unknown][]) =>
    void (this.now = {
      ...this.now,
      ...Object.fromEntries(values),
      privacyRevision: (this.now.privacyRevision ?? 0) + 1,
    });
}

type Name = keyof Commands;
type Handlers = {
  [K in Name]?: (
    request: Commands[K]['request'],
  ) => Commands[K]['response'] | Promise<Commands[K]['response']>;
};
export type Call = { name: string; request: unknown };
type Watcher = { onmessage: (event: AppEvent) => void };

const empty = { items: [], nextCursor: null };

/** Opens the app with a mocked core. `calls` lists what the interface asked for. */
export async function open(state: SessionState, handlers: Handlers = {}) {
  const calls: Call[] = [];
  let watcher: Watcher | undefined;
  let runWatcher: { onmessage: (run: ActiveRun | null) => void } | undefined;
  const all: Handlers = {
    app_status: () => ({ appVersion: '9.8.7', schemaVersion: 7, hasPolicy: true, session: state }),
    settings_update: (value) => value,
    profile_me: () => own(),
    feed_list: () => ({ ...empty, savedAtMs: null }),
    post_pending: () => [],
    post_list: () => empty,
    post_get: ({ postId }) => post(postId),
    comment_list: () => empty,
    friends_list: () => empty,
    group_list: () => ({ lists: { groups: [], invites: [], declined: [] }, savedAtMs: null }),
    group_get: () => ({ group: group(), savedAtMs: null }),
    group_posts: () => empty,
    notification_unread: () => ({ count: 0 }),
    activity_list: () => empty,
    plan_get: ({ fromDate, toDate }) => {
      const days = [];
      for (let date = fromDate; date <= toDate; date = addDays(date, 1))
        days.push({ date, restScheduleId: null, workouts: [] });
      return { today: today(), days };
    },
    analytics_get: () => ({
      periods: [],
      types: [],
      weeksInARow: 0,
      bestWeeksInARow: 0,
      records: [],
      strength: [],
    }),
    recap_get: () => ({ years: [], recap: null }),
    training_get: () => ({ muscles: [], gymWeeks: [], runWeeks: [], bestRuns: [] }),
    personal_get: () => personalView(),
    program_list: () => programs,
    gym_suggest: () => suggestion(),
    companion_get: () => companion(),
    companion_seen: () => companion(),
    coach_get: () => coachView(),
    coach_service: () => ({ service: 'Google', used: 0, limit: 10, isAdmin: false }),
    coach_review_get: () => workoutReview(),
    goal_list: () => ({ today: today(), goals: [], habits: [] }),
    exercise_list: () => [],
    routine_list: () => [],
    reminder_status: () => ({
      settings: { enabled: true, quietFrom: null, quietUntil: null },
      allowed: true,
      backgroundRestricted: false,
      nextAtMs: null,
    }),
    run_check: () => ({ problem: null, asksPermission: false, warnings: [], maker: 'OTHER' }),
    health_status: () => healthStatus({ availability: 'UNAVAILABLE' }),
    activity_origin: () => ({ imported: null, same: [] }),
    health_steps: () => [],
    ...handlers,
  };
  mockIPC(async (name, args) => {
    const request = (args as { request?: unknown }).request;
    if (name === 'app_watch') watcher = (args as { channel: Watcher }).channel;
    if (name === 'run_watch') runWatcher = (args as { channel: typeof runWatcher }).channel;
    calls.push({ name, request });
    const handler = all[name as Name] as ((request: unknown) => unknown) | undefined;
    return handler ? handler(request) : null;
  });
  render(App);
  await waitFor(() => expect(document.querySelector('[data-current]')).not.toBeNull());
  return {
    calls,
    asked: (name: Name) => calls.filter((call) => call.name === name).map((call) => call.request),
    replace: (more: Handlers) => Object.assign(all, more),
    tellRun: (now: ActiveRun | null) => {
      if (!runWatcher) throw new Error('nothing watches the run');
      runWatcher.onmessage(now);
    },
    /** What Rust sends by itself. */
    tell: (event: AppEvent) => {
      if (!watcher) throw new Error('nothing watches');
      watcher.onmessage(event);
    },
  };
}

export async function closeApp() {
  cleanup();
  clearMocks();
  session.status = undefined;
  me.reset();
  posts.reset();
  groups.reset();
  notifications.reset();
  run.tell(null);
  notice.clear();
  // Without a core, the settings follow the phone again.
  await settings.start();
  useLanguage('EN');
}

/** The open screen. Screens below it stay in the page, but are hidden. */
export const page = () => within(document.querySelector<HTMLElement>('[data-current]') ?? document.body);
export const dialog = () => screen.findByRole('dialog').then((element) => within(element));

/** Looks on the open screen each time, because it can change while the test waits. */
export const button = (name: string | RegExp) =>
  waitFor(() => page().getByRole<HTMLButtonElement>('button', { name }));
export async function tap(name: string | RegExp) {
  const found = await button(name);
  // A browser moves the focus to a tapped button. jsdom does not.
  found.focus();
  await fireEvent.click(found);
}
export const tab = async (name: string) =>
  void (await fireEvent.click(within(await screen.findByRole('navigation')).getByRole('button', { name })));
/** The app begins with training. */
export async function openFeed(handlers: Handlers = {}) {
  const app = await open('SIGNED_IN', handlers);
  await tab('Feed');
  await title('Feed');
  return app;
}
/** The friends open above the feed. */
export async function openFriends() {
  await tab('Feed');
  await title('Feed');
  await tap('Friends');
  await title('Friends');
}
/** Opens a part of the settings. */
export async function openSetting(name: string) {
  await tab('Profile');
  await tap('Settings');
  await title('Settings');
  // Some rows have a second line.
  await tap(new RegExp(`^${name}`));
  await title(name);
}
const BELOW: Record<string, string> = {
  Routines: 'Plan',
  Reminders: 'Plan',
  'Ready-made plans': 'Plan',
  'Goals and habits': 'Progress',
  'Run history': 'Progress',
};
/** Opens one of the links on the training tab, or one on the screen behind it. */
export async function openLink(name: string) {
  await tab('Training');
  for (const link of [BELOW[name], name]) {
    if (!link) continue;
    await tap(new RegExp(`^${link}`));
    await title(link);
  }
}
export const choose = async (label: string, value: string) =>
  void (await fireEvent.change(await page().findByLabelText(label), { target: { value } }));
export const answer = async (name: string | RegExp) =>
  void (await fireEvent.click((await dialog()).getByRole('button', { name })));
export const type = async (label: string, value: string) =>
  void (await fireEvent.input(await page().findByLabelText(label), { target: { value } }));
export const title = (name: string) =>
  waitFor(() => expect(page().getByRole('heading', { level: 1 })).toHaveTextContent(name));
/** An answer that arrives when the test says so. */
export function later<T>() {
  let arrive: (value: T) => void = () => {};
  const answer = new Promise<T>((resolve) => (arrive = resolve));
  return { answer, arrive };
}
/** Android's back gesture. */
export const goBack = () => history.back();
