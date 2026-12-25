import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { expect } from 'vitest';

import App from '../App.svelte';
import { useLanguage } from '../lib/i18n';
import type {
  AppEvent,
  Commands,
  ErrorCode,
  FieldError,
  IpcError,
  MyProfile,
  Person,
  Post,
  RelationshipKind,
  SessionState,
  UserCard,
} from '../lib/ipc';
import { me } from '../lib/me.svelte';
import { notice } from '../lib/notice.svelte';
import { posts } from '../lib/posts.svelte';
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
  revision: 1,
};

export const post = (id: string, changes: Partial<Post> = {}): Post => ({
  id,
  author: binh,
  caption: `Caption ${id}`,
  visibility: null,
  // Only the author receives these two.
  revision: changes.visibility ? 1 : null,
  media: [{ mediaId: `${id}-media`, width: 800, height: 600 }],
  publishedAtMs: 1_700_000_000_000,
  reactions: [],
  myReaction: null,
  commentCount: 0,
  ...changes,
});

export const person = (kind: RelationshipKind, isCloseFriend = false): Person => ({
  user: binh,
  relationship: { kind, isCloseFriend },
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

/**
 * Something that several phones change, as Rust and the server handle it: a change counts only for the current
 * revision, and one that is outdated succeeds only when everything is as asked already.
 */
export class Shared<T extends { revision: number | null }> {
  constructor(public now: T) {}

  change = (request: { revision: number }): T => {
    const now = this.now as Record<string, unknown>;
    const asked = Object.entries(request).filter(
      ([key, value]) => key !== 'revision' && key in now && value !== null,
    );
    if (request.revision === this.now.revision) {
      return (this.now = { ...this.now, ...Object.fromEntries(asked), revision: request.revision + 1 });
    }
    if (asked.every(([key, value]) => String(now[key]) === String(value))) return this.now;
    return fail('CONFLICT', ['revision', 'outdated']);
  };

  /** Another phone always knows the current state. */
  elsewhere = (values: Partial<T>) =>
    void (this.now = { ...this.now, ...values, revision: (this.now.revision ?? 0) + 1 });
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
  const all: Handlers = {
    app_status: () => ({ appVersion: '9.8.7', schemaVersion: 3, session: state }),
    settings_update: (value) => value,
    profile_me: () => ({ profile, savedAtMs: null }),
    feed_list: () => ({ ...empty, savedAtMs: null }),
    post_pending: () => [],
    post_list: () => empty,
    post_get: ({ postId }) => post(postId),
    comment_list: () => empty,
    friends_list: () => empty,
    activity_list: () => empty,
    health_status: () => ({ availability: 'UNAVAILABLE', granted: [], lastSyncMs: null }),
    ...handlers,
  };
  mockIPC(async (name, args) => {
    const request = (args as { request?: unknown }).request;
    if (name === 'app_watch') watcher = (args as { channel: Watcher }).channel;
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
export const answer = async (name: string) =>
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
