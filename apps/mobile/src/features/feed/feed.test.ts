import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, expect, test, vi } from 'vitest';

import {
  call,
  type Comment,
  type Feed,
  type PendingPost,
  type Post,
  type PostVisibility,
  type UpdatePostRequest,
} from '../../lib/ipc';
import { notice } from '../../lib/notice.svelte';
import { posts } from '../../lib/posts.svelte';
import {
  an,
  answer,
  binh,
  button,
  closeApp,
  dialog,
  fail,
  goBack,
  later,
  open,
  own,
  page,
  post,
  Shared,
  tab,
  tap,
  title,
  type,
} from '../../test/app';
import Picture from './Picture.svelte';

afterEach(closeApp);

const feed = (items: Post[], nextCursor: string | null = null, savedAtMs: number | null = null): Feed => ({
  items,
  nextCursor,
  savedAtMs,
});
const picture = { width: 800, height: 600, alt: 'A hill' };
/** How many timers wait. Svelte's own ones, which last no time, end first. */
const waiting = async () => {
  await vi.advanceTimersByTimeAsync(0);
  return vi.getTimerCount();
};
const menu = 'Actions for the post by Binh Example';
/** The revisions of a post that nobody has changed. */
const first = { wordsRevision: 1, privacyRevision: 1 };
const mine = post('mine', { author: an, visibility: 'CLOSE_FRIENDS' });

test('an empty feed says so and offers to find friends', async () => {
  await open('SIGNED_IN');
  expect(await page().findByText(/Nothing here yet/)).toBeInTheDocument();
  await tap('Find people');
  await title('Find people');
});

test('a post shows its picture with size and name, and its audience only to the author', async () => {
  await open('SIGNED_IN', { feed_list: () => feed([post('p1'), mine]) });
  const picture = await page().findByAltText('Picture by Binh Example');
  expect(picture).toHaveAttribute('src', 'http://media.localhost/post/p1/p1-media');
  expect(picture).toHaveAttribute('width', '800');
  expect(picture).toHaveAttribute('height', '600');
  expect(page().getAllByText(/^Visible to/)).toHaveLength(1);
  expect(page().getByText('Visible to your close friends')).toBeInTheDocument();
});

test('a picture that cannot be loaded leaves a text and can be tried again', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  try {
    render(Picture, { ...picture, src: 'http://media.localhost/post/p1/m1' });
    const seen = new Set<HTMLElement>();
    for (const pause of [1000, 2000, 4000]) {
      const image = screen.getByAltText('A hill');
      seen.add(image);
      await fireEvent.error(image);
      await vi.advanceTimersByTimeAsync(pause - 1);
      expect(screen.getByAltText('A hill')).toBe(image);
      await vi.advanceTimersByTimeAsync(1);
      // A new element, because a browser does not load an unchanged address again.
      expect(seen).not.toContain(screen.getByAltText('A hill'));
      // Rust refuses an address with a query.
      expect(screen.getByAltText('A hill')).toHaveAttribute('src', 'http://media.localhost/post/p1/m1');
      expect(screen.queryByText('The picture is not available.')).toBeNull();
    }
    await fireEvent.error(screen.getByAltText('A hill'));
    expect(screen.getByText('The picture is not available.')).toBeInTheDocument();
    expect(await waiting()).toBe(0);
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
    await fireEvent.error(screen.getByAltText('A hill'));
    expect(screen.getByAltText('A hill')).toBeInTheDocument();
  } finally {
    vi.useRealTimers();
  }
});

test('a picture with another address starts again, and one that is gone asks no more', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  try {
    const view = render(Picture, { ...picture, src: 'http://media.localhost/post/p1/m1' });
    const load = () => screen.getByAltText('A hill');
    for (const pause of [1000, 2000, 4000]) {
      await fireEvent.error(load());
      await vi.advanceTimersByTimeAsync(pause);
    }
    await fireEvent.error(load());
    await view.rerender({ src: 'http://media.localhost/post/p2/m2' });
    expect(load()).toHaveAttribute('src', 'http://media.localhost/post/p2/m2');
    await fireEvent.error(load());
    expect(await waiting()).toBe(1);
    await view.rerender({ src: 'http://media.localhost/post/p3/m3' });
    expect(await waiting()).toBe(0);
    const third = load();
    await vi.advanceTimersByTimeAsync(10_000);
    expect(load()).toBe(third);
    await fireEvent.error(load());
    view.unmount();
    expect(await waiting()).toBe(0);
  } finally {
    vi.useRealTimers();
  }
});

test('further pages are added once, and an old position starts again', async () => {
  const app = await open('SIGNED_IN', {
    feed_list: ({ cursor }) =>
      cursor === 'two'
        ? feed([post('p1'), post('p2')], 'old')
        : cursor === 'old'
          ? fail('VALIDATION', ['cursor', 'format'])
          : feed([post('p1')], 'two'),
  });
  await tap('Load more');
  expect(await page().findByText('Caption p2')).toBeInTheDocument();
  expect(page().getAllByText('Caption p1')).toHaveLength(1);
  await tap('Load more');
  await waitFor(() => expect(page().queryByText('Caption p2')).toBeNull());
  expect(app.asked('feed_list').map((request) => (request as { cursor: unknown }).cursor)).toEqual([
    null,
    'two',
    'old',
    null,
  ]);
});

test('a failed feed can be tried again', async () => {
  const app = await open('SIGNED_IN', { feed_list: () => fail('INTERNAL') });
  expect(await page().findByRole('alert')).toHaveTextContent('Something went wrong');
  app.replace({ feed_list: () => feed([post('p1')]) });
  await tap('Try again');
  expect(await page().findByText('Caption p1')).toBeInTheDocument();
  expect(page().queryByRole('alert')).toBeNull();
});

test('offline, the saved page is marked, and an open post keeps its text without comments', async () => {
  await open('SIGNED_IN', {
    feed_list: () => feed([post('p1')], null, 1_700_000_000_000),
    post_get: () => fail('OFFLINE'),
    comment_list: () => fail('OFFLINE'),
  });
  expect(await page().findByText(/You are offline. This was saved on/)).toBeInTheDocument();
  await tap('0 comments');
  await title('Post');
  expect(await page().findByText('Caption p1')).toBeInTheDocument();
  expect(await page().findByText('Comments need a connection.')).toBeInTheDocument();
});

test('quick taps on reactions send one request at a time and end with the last choice', async () => {
  const release: (() => void)[] = [];
  const app = await open('SIGNED_IN', {
    feed_list: () => feed([post('p1')]),
    reaction_set: ({ kind }) =>
      new Promise((resolve) => release.push(() => resolve(post('p1', { myReaction: kind })))),
  });
  await tap('On fire, 0');
  await tap('Love it, 0');
  await tap('Strong, 0');
  await waitFor(() => expect(release).toHaveLength(1));
  release[0]?.();
  await waitFor(() => expect(release).toHaveLength(2));
  release[1]?.();
  await waitFor(async () => expect(await button('Strong, 0')).toHaveAttribute('aria-pressed', 'true'));
  expect(app.asked('reaction_set')).toEqual([
    { postId: 'p1', kind: 'FIRE' },
    { postId: 'p1', kind: 'STRONG' },
  ]);
  await tap('Strong, 0');
  await waitFor(() => expect(app.asked('reaction_set')).toHaveLength(3));
  expect(app.asked('reaction_set')[2]).toEqual({ postId: 'p1', kind: null });
  release[2]?.();
});

test('a refused reaction goes back and says why', async () => {
  await open('SIGNED_IN', { feed_list: () => feed([post('p1')]), reaction_set: () => fail('OFFLINE') });
  await tap('On fire, 0');
  expect(await page().findByRole('alert')).toHaveTextContent('You are offline');
  expect(await button('On fire, 0')).toHaveAttribute('aria-pressed', 'false');
});

test('a post that is gone leaves the feed', async () => {
  await open('SIGNED_IN', {
    feed_list: () => feed([post('p1'), post('p2')]),
    reaction_set: () => fail('NOT_FOUND'),
  });
  await fireEvent.click((await page().findAllByRole('button', { name: 'On fire, 0' }))[0] as HTMLElement);
  await waitFor(() => expect(page().queryByText('Caption p1')).toBeNull());
  expect(page().getByText('Caption p2')).toBeInTheDocument();
  expect(screen.getByText('This post is not available.')).toBeInTheDocument();
});

test('a post is hidden and brought back', async () => {
  const app = await open('SIGNED_IN', { feed_list: () => feed([post('p1')]) });
  await tap(menu);
  expect((await dialog()).queryByRole('button', { name: 'Delete' })).toBeNull();
  await answer('Hide from my feed');
  await waitFor(() => expect(page().queryByText('Caption p1')).toBeNull());
  await fireEvent.click(await screen.findByRole('button', { name: 'Undo' }));
  expect(await page().findByText('Caption p1')).toBeInTheDocument();
  expect(app.asked('post_set_hidden')).toEqual([
    { postId: 'p1', on: true },
    { postId: 'p1', on: false },
  ]);
});

test('deleting a post asks first and says what cannot be recalled', async () => {
  const app = await open('SIGNED_IN', { feed_list: () => feed([mine]) });
  await tap('Actions for the post by An Example');
  expect((await dialog()).queryByRole('button', { name: /Hide/ })).toBeNull();
  await answer('Delete');
  await waitFor(() => expect(screen.getByText(/Screenshots and copies/)).toBeInTheDocument());
  expect(app.asked('post_delete')).toHaveLength(0);
  await answer('Delete');
  await waitFor(() => expect(page().queryByText('Caption mine')).toBeNull());
  expect(app.asked('post_delete')).toEqual([{ postId: 'mine' }]);
});

test('an edited post is shown at once, and an error keeps the text', async () => {
  const app = await open('SIGNED_IN', {
    feed_list: () => feed([mine]),
    post_update: () => fail('VALIDATION', ['caption', 'tooLong']),
  });
  await tap('Actions for the post by An Example');
  await answer('Edit');
  await title('Edit post');
  await type('Caption (optional)', 'New words');
  await tap('Save');
  const field = await page().findByLabelText('Caption (optional)');
  await waitFor(() => expect(field).toHaveAccessibleDescription('Use at most 1,000 characters.'));
  expect(field).toHaveValue('New words');
  app.replace({
    post_update: (request) => ({ ...mine, caption: request.caption, visibility: request.visibility }),
  });
  await fireEvent.click(page().getByRole('radio', { name: 'Only me' }));
  await tap('Save');
  await title('Feed');
  expect(page().getByText('New words')).toBeInTheDocument();
  expect(page().getByText('Visible only to you')).toBeInTheDocument();
});

test('editing the words shows the current audience and leaves it as it is', async () => {
  const app = await open('SIGNED_IN', {
    // An older copy: the audience was made smaller on another phone.
    feed_list: () => feed([post('mine', { author: an, visibility: 'FRIENDS' })]),
    post_get: () => post('mine', { author: an, visibility: 'ONLY_ME' }),
    post_update: ({ caption }) => post('mine', { author: an, caption, visibility: 'ONLY_ME' }),
  });
  await tap('Actions for the post by An Example');
  await answer('Edit');
  await title('Edit post');
  expect(await page().findByRole('radio', { name: 'Only me' })).toBeChecked();
  await type('Caption (optional)', 'Fixed words');
  await tap('Save');
  await title('Feed');
  expect(app.asked('post_update')).toEqual([
    { postId: 'mine', ...first, caption: 'Fixed words', visibility: null },
  ]);
  expect(page().getByText('Visible only to you')).toBeInTheDocument();
});

test('changing the audience sends only the audience', async () => {
  const app = await open('SIGNED_IN', {
    feed_list: () => feed([mine]),
    post_get: () => mine,
    post_update: () => ({ ...mine, visibility: 'ONLY_ME' }),
  });
  await tap('Actions for the post by An Example');
  await answer('Edit');
  await title('Edit post');
  await fireEvent.click(await page().findByRole('radio', { name: 'Only me' }));
  await tap('Save');
  await title('Feed');
  expect(app.asked('post_update')).toEqual([
    { postId: 'mine', ...first, caption: null, visibility: 'ONLY_ME' },
  ]);
});

test('a post is edited only when its current audience is known', async () => {
  const app = await open('SIGNED_IN', { feed_list: () => feed([mine]), post_get: () => fail('OFFLINE') });
  await tap('Actions for the post by An Example');
  await answer('Edit');
  await title('Edit post');
  expect(await page().findByRole('alert')).toHaveTextContent('You are offline');
  expect(page().queryByRole('button', { name: 'Save' })).toBeNull();
  app.replace({ post_get: () => mine });
  await tap('Try again');
  expect(await page().findByRole('radio', { name: 'Close friends' })).toBeChecked();
});

test('an older answer that arrives late does not undo a change', async () => {
  const shared = post('mine', { author: an, visibility: 'FRIENDS' });
  const app = await open('SIGNED_IN', {
    feed_list: () => feed([shared]),
    post_get: () => shared,
    post_update: () => ({ ...shared, visibility: 'ONLY_ME' }),
  });
  await page().findByText('Visible to your friends');
  const old = later<Feed>();
  app.replace({ feed_list: () => old.answer });
  await tap('Refresh');
  await tap('Actions for the post by An Example');
  await answer('Edit');
  await title('Edit post');
  await fireEvent.click(await page().findByRole('radio', { name: 'Only me' }));
  await tap('Save');
  await title('Feed');
  expect(await page().findByText('Visible only to you')).toBeInTheDocument();
  old.arrive(feed([shared, post('p2')]));
  await page().findByText('Caption p2');
  expect(page().getByText('Visible only to you')).toBeInTheDocument();
});

test('the answer to a change that crosses a newer one does not make the audience certain', async () => {
  const only = post('mine', { author: an, visibility: 'ONLY_ME' });
  let read: () => Post = () => fail('OFFLINE');
  await open('SIGNED_IN', { post_get: () => read(), post_update: () => fail('OFFLINE') });
  const slow = later<Post>();
  const change = posts.change('mine', slow.answer);
  // A later choice for more people is lost, and the post cannot be read.
  const wider = { postId: 'mine', ...first, caption: null, visibility: 'FRIENDS' as const };
  await posts.change('mine', call('post_update', wider)).catch(() => undefined);
  slow.arrive(only);
  await change;
  expect(posts.isUnsure('mine')).toBe(true);
  read = () => ({ ...only, visibility: 'FRIENDS' });
  await posts.load('mine');
  expect(posts.isUnsure('mine')).toBe(false);
  expect(posts.get('mine')?.visibility).toBe('FRIENDS');
});

test('a deleted post does not come back with an older answer, but with a newer one', async () => {
  const app = await open('SIGNED_IN', { feed_list: () => feed([mine]) });
  await page().findByText('Caption mine');
  const old = later<Feed>();
  app.replace({ feed_list: () => old.answer });
  await tap('Refresh');
  await tap('Actions for the post by An Example');
  await answer('Delete');
  await waitFor(() => expect(screen.getByText('Delete this post?')).toBeInTheDocument());
  await answer('Delete');
  await waitFor(() => expect(page().queryByText('Caption mine')).toBeNull());
  old.arrive(feed([mine, post('p2')]));
  await page().findByText('Caption p2');
  expect(page().queryByText('Caption mine')).toBeNull();
  // For example a post that its author shared with this person again.
  app.replace({ feed_list: () => feed([mine]) });
  await tap('Refresh');
  expect(await page().findByText('Caption mine')).toBeInTheDocument();
});

test('when two changes of one post cross, the lists are read again', async () => {
  const shared = post('mine', { author: an, visibility: 'FRIENDS' });
  const reaction = later<Post>();
  let now = shared;
  const app = await open('SIGNED_IN', {
    feed_list: () => feed([now]),
    post_get: () => now,
    reaction_set: () => reaction.answer,
    post_update: () => (now = { ...shared, visibility: 'ONLY_ME', myReaction: 'FIRE' }),
  });
  await tap('On fire, 0');
  await tap('Actions for the post by An Example');
  await answer('Edit');
  await title('Edit post');
  await fireEvent.click(await page().findByRole('radio', { name: 'Only me' }));
  await tap('Save');
  await title('Feed');
  const asked = app.asked('feed_list').length;
  reaction.arrive({ ...shared, myReaction: 'FIRE' });
  await waitFor(() => expect(app.asked('feed_list')).toHaveLength(asked + 1));
  expect(await page().findByText('Visible only to you')).toBeInTheDocument();
  expect(await button('On fire, 0')).toHaveAttribute('aria-pressed', 'true');
});

const comment = (id: string, changes: Partial<Comment> = {}): Comment => ({
  id,
  author: binh,
  body: `Words ${id}`,
  createdAtMs: 1_700_000_000_000,
  canDelete: false,
  ...changes,
});

async function openPost(handlers: Parameters<typeof open>[1] = {}) {
  const app = await open('SIGNED_IN', { feed_list: () => feed([post('p1')]), ...handlers });
  await tap('0 comments');
  await title('Post');
  return app;
}

test('a comment is sent once, shown at the end, and the count is read again', async () => {
  const app = await openPost({
    comment_list: () => ({ items: [comment('c1')], nextCursor: null }),
    comment_create: ({ body }) => comment('c2', { author: an, body, canDelete: true }),
  });
  await page().findByText('Words c1');
  await type('Your comment', 'Well done');
  const send = await button('Send');
  await Promise.all([fireEvent.click(send), fireEvent.click(send), fireEvent.click(send)]);
  expect(await page().findByText('Well done')).toBeInTheDocument();
  await waitFor(() => expect(page().getByLabelText('Your comment')).toHaveValue(''));
  expect(app.asked('comment_create')).toEqual([{ postId: 'p1', body: 'Well done' }]);
  await waitFor(() => expect(app.asked('post_get')).toHaveLength(2));
});

test('a comment that was not sent keeps its text', async () => {
  await openPost({ comment_create: () => fail('OFFLINE') });
  await type('Your comment', 'Well done');
  await tap('Send');
  expect(await page().findByRole('alert')).toHaveTextContent('You are offline');
  expect(page().getByLabelText('Your comment')).toHaveValue('Well done');
});

test('a comment is deleted only where the server allows it, after a question', async () => {
  const app = await openPost({
    comment_list: () => ({
      items: [comment('c1'), comment('c2', { author: an, canDelete: true })],
      nextCursor: null,
    }),
    comment_delete: () => fail('NOT_FOUND'),
  });
  await tap('Actions for the comment by Binh Example');
  expect((await dialog()).queryByRole('button', { name: 'Delete' })).toBeNull();
  await answer('Cancel');
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  await tap('Actions for the comment by An Example');
  expect((await dialog()).queryByRole('button', { name: 'Report' })).toBeNull();
  await answer('Delete');
  await waitFor(() => expect(screen.getByText('Delete this comment?')).toBeInTheDocument());
  await answer('Delete');
  // It was deleted elsewhere already, which is what the person wanted.
  await waitFor(() => expect(page().queryByText('Words c2')).toBeNull());
  expect(page().queryByRole('alert')).toBeNull();
  expect(app.asked('comment_delete')).toEqual([{ commentId: 'c2' }]);
});

test('a report needs a reason and is confirmed', async () => {
  const app = await open('SIGNED_IN', { feed_list: () => feed([post('p1')]) });
  await tap(menu);
  await answer('Report');
  await title('Report');
  await tap('Send report');
  expect(await page().findByText('Choose a reason.')).toBeInTheDocument();
  expect(app.asked('report_create')).toHaveLength(0);
  await fireEvent.click(page().getByRole('radio', { name: 'Spam' }));
  await type('More details (optional)', 'Many times');
  await tap('Send report');
  await title('Feed');
  expect(await screen.findByText(/Your report was received/)).toBeInTheDocument();
  expect(app.asked('report_create')).toEqual([
    { targetKind: 'POST', targetId: 'p1', reason: 'SPAM', details: 'Many times' },
  ]);
});

test('a report that is answered after the person left the form closes nothing else', async () => {
  const sent = later<null>();
  const app = await open('SIGNED_IN', {
    feed_list: () => feed([post('p1')]),
    report_create: () => sent.answer,
  });
  await tap('0 comments');
  await title('Post');
  await tap(menu);
  await answer('Report');
  await title('Report');
  await fireEvent.click(page().getByRole('radio', { name: 'Spam' }));
  await tap('Send report');
  await waitFor(() => expect(app.asked('report_create')).toHaveLength(1));
  goBack();
  await title('Post');
  sent.arrive(null);
  expect(await screen.findByText(/Your report was received/)).toBeInTheDocument();
  await new Promise((resolve) => setTimeout(resolve, 20));
  await title('Post');
});

test('an edit that is answered after the person left the form closes nothing else', async () => {
  const saved = later<Post>();
  const app = await open('SIGNED_IN', {
    feed_list: () => feed([mine]),
    post_get: () => mine,
    post_update: () => saved.answer,
  });
  await tap('0 comments');
  await title('Post');
  await tap('Actions for the post by An Example');
  await answer('Edit');
  await title('Edit post');
  await type('Caption (optional)', 'New words');
  await tap('Save');
  await waitFor(() => expect(app.asked('post_update')).toHaveLength(1));
  goBack();
  await title('Post');
  saved.arrive({ ...mine, caption: 'New words' });
  expect(await page().findByText('New words')).toBeInTheDocument();
  await new Promise((resolve) => setTimeout(resolve, 20));
  await title('Post');
});

const draft = { draftId: 'd1', width: 400, height: 300 };
const pending: PendingPost = {
  postId: 'd1',
  caption: 'Morning run',
  visibility: 'FRIENDS',
  state: 'WAITING',
  errorKey: null,
  group: null,
};

test('composing starts with the default audience, names it in words and publishes once', async () => {
  const app = await open('SIGNED_IN', {
    profile_me: () => own({ defaultVisibility: 'FRIENDS' }),
    media_pick: () => draft,
    post_publish: () => pending,
  });
  await tap('Share a photo');
  expect(await page().findByText('All your friends will see this post.')).toBeInTheDocument();
  expect(page().queryByRole('button', { name: 'Publish' })).toBeNull();
  await tap('Choose a photo');
  expect(await page().findByAltText('The photo you chose')).toHaveAttribute(
    'src',
    'http://media.localhost/draft/d1',
  );
  await fireEvent.click(page().getByRole('radio', { name: 'Only me' }));
  expect(page().getByText('Only you will see this post.')).toBeInTheDocument();
  await type('Caption (optional)', 'Morning run');
  const publish = await button('Publish');
  await Promise.all([fireEvent.click(publish), fireEvent.click(publish)]);
  await title('Feed');
  expect(await page().findByText('Waiting for a connection')).toBeInTheDocument();
  expect(app.asked('post_publish')).toEqual([
    { draftId: 'd1', caption: 'Morning run', visibility: 'ONLY_ME', groupId: null },
  ]);
  expect(app.asked('media_discard')).toHaveLength(0);
});

test('a post that is accepted after the person left the form closes nothing else', async () => {
  const accepted = later<PendingPost>();
  const app = await open('SIGNED_IN', {
    feed_list: () => feed([post('p1')]),
    media_pick: () => draft,
    post_publish: () => accepted.answer,
  });
  await tap('Share a photo');
  await tap('Choose a photo');
  await tap('Publish');
  await waitFor(() => expect(app.asked('post_publish')).toHaveLength(1));
  goBack();
  await title('Feed');
  await tap('0 comments');
  await title('Post');
  accepted.arrive(pending);
  await new Promise((resolve) => setTimeout(resolve, 20));
  await title('Post');
});

test('without a known default audience only the person sees a new post', async () => {
  await open('SIGNED_IN', { profile_me: () => fail('OFFLINE') });
  await tap('Share a photo');
  expect(await page().findByText('Only you will see this post.')).toBeInTheDocument();
});

test('a closed picker changes nothing, an unreadable file is explained, and a left draft is deleted', async () => {
  const app = await open('SIGNED_IN', {
    media_pick: () => null,
    media_capture: () => fail('VALIDATION', ['file', 'notAnImage']),
  });
  await tap('Share a photo');
  await type('Caption (optional)', 'Kept words');
  await tap('Choose a photo');
  await waitFor(() => expect(app.asked('media_pick')).toHaveLength(1));
  expect(page().queryByRole('alert')).toBeNull();
  await tap('Take a photo');
  expect(await page().findByRole('alert')).toHaveTextContent('This file cannot be used as a picture.');
  expect(page().getByLabelText('Caption (optional)')).toHaveValue('Kept words');
  app.replace({ media_pick: () => draft });
  await tap('Choose a photo');
  await page().findByAltText('The photo you chose');
  goBack();
  await title('Feed');
  await waitFor(() => expect(app.asked('media_discard')).toEqual([{ draftId: 'd1' }]));
});

test('a failed post shows the reason and can be sent again or deleted', async () => {
  const failed: PendingPost = { ...pending, state: 'FAILED', errorKey: 'error.capabilityUnavailable' };
  const app = await open('SIGNED_IN', {
    post_pending: () => [failed],
    post_retry: () => fail('STORAGE'),
  });
  expect(await page().findByText('Could not be sent')).toBeInTheDocument();
  expect(page().getByText('This is not available right now.')).toBeInTheDocument();
  expect(page().getByText('Visible to your friends')).toBeInTheDocument();
  await tap('Try again');
  expect(await page().findByRole('alert')).toHaveTextContent('Check free space');
  await tap('Do not send');
  expect((await dialog()).getByText(/will not be published/)).toBeInTheDocument();
  await answer('Do not send');
  await waitFor(() => expect(page().queryByText('Could not be sent')).toBeNull());
  expect(app.asked('post_cancel')).toEqual([{ postId: 'd1' }]);
});

test.each([
  ['field.file.tooLarge', /This file is too large/],
  ['field.file.notUploaded', /The picture did not arrive/],
])('a refused picture of a post is explained: %s', async (errorKey, text) => {
  await open('SIGNED_IN', { post_pending: () => [{ ...pending, state: 'FAILED', errorKey }] });
  expect(await page().findByText(text)).toBeInTheDocument();
});

test('a waiting post is read again when Rust says that it changed, and never by itself', async () => {
  vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] });
  try {
    const app = await open('SIGNED_IN', { post_pending: () => [pending] });
    await page().findByText('Waiting for a connection');
    const asked = app.asked('post_pending').length;
    vi.advanceTimersByTime(30_000);
    expect(app.asked('post_pending')).toHaveLength(asked);
    app.replace({ post_pending: () => [{ ...pending, state: 'UPLOADING' }] });
    app.tell('POSTS_CHANGED');
    expect(await page().findByText('Sending')).toBeInTheDocument();
    app.replace({
      post_pending: () => [],
      feed_list: () => feed([post('d1', { author: an, caption: 'Morning run' })]),
    });
    app.tell('POSTS_CHANGED');
    expect(await screen.findByText('Your post is published.')).toBeInTheDocument();
    expect(page().queryByText('Not sent yet')).toBeNull();
    expect(page().getByText('Morning run')).toBeInTheDocument();
  } finally {
    vi.useRealTimers();
  }
});

test('a change during a check is not lost', async () => {
  const release: ((list: PendingPost[]) => void)[] = [];
  const app = await open('SIGNED_IN', {
    post_pending: () => new Promise((resolve) => release.push(resolve)),
  });
  await waitFor(() => expect(release).toHaveLength(1));
  app.tell('POSTS_CHANGED');
  await new Promise((resolve) => setTimeout(resolve));
  release[0]?.([]);
  await waitFor(() => expect(release).toHaveLength(2));
  release[1]?.([pending]);
  expect(await page().findByText('Waiting for a connection')).toBeInTheDocument();
});

test('an answer that is older than the last change does not stay', async () => {
  let sent: ((post: PendingPost) => void) | undefined;
  const app = await open('SIGNED_IN', {
    media_pick: () => draft,
    post_publish: () => new Promise((resolve) => (sent = resolve)),
  });
  await tap('Share a photo');
  await tap('Choose a photo');
  await tap('Publish');
  await waitFor(() => expect(app.asked('post_publish')).toHaveLength(1));
  // The post is sent before the answer to `post_publish` arrives.
  app.tell('POSTS_CHANGED');
  await new Promise((resolve) => setTimeout(resolve));
  sent?.(pending);
  await title('Feed');
  await waitFor(() => expect(page().queryByText('Not sent yet')).toBeNull());
});

test('only a missing camera is called a missing camera', async () => {
  await open('SIGNED_IN', {
    media_pick: () => fail('CAPABILITY_UNAVAILABLE'),
    media_capture: () => fail('CAPABILITY_UNAVAILABLE'),
  });
  await tap('Share a photo');
  await tap('Take a photo');
  expect(await page().findByRole('alert')).toHaveTextContent('No camera app is available');
  await tap('Choose a photo');
  await waitFor(() =>
    expect(page().getByRole('alert')).toHaveTextContent('This is not available right now.'),
  );
});

test('when reading the feed again fails, trying again reads its first page', async () => {
  const app = await open('SIGNED_IN', { feed_list: () => feed([post('p1')], 'two') });
  await page().findByText('Caption p1');
  app.replace({ feed_list: () => fail('INTERNAL') });
  await tap('Refresh');
  await page().findByRole('alert');
  app.replace({ feed_list: () => feed([post('p9')]) });
  await tap('Try again');
  expect(await page().findByText('Caption p9')).toBeInTheDocument();
  expect(app.asked('feed_list').at(-1)).toEqual({ cursor: null });
});

async function editMine(handlers: Parameters<typeof open>[1]) {
  const app = await open('SIGNED_IN', { feed_list: () => feed([mine]), post_get: () => mine, ...handlers });
  await tap('Actions for the post by An Example');
  await answer('Edit');
  await title('Edit post');
  await page().findByRole('radio', { name: 'Close friends' });
  return app;
}
const audience = (name: string) => page().getByRole('radio', { name });

test('after a lost answer, taking back a wider audience and new words reaches the server', async () => {
  let real = mine;
  const app = await editMine({
    feed_list: () => feed([real]),
    post_get: () => real,
    post_update: ({ caption, visibility }) => {
      real = { ...real, caption: caption ?? real.caption, visibility: visibility ?? real.visibility };
      return app.asked('post_update').length === 1 ? fail('OFFLINE') : real;
    },
  });
  await fireEvent.click(audience('Friends'));
  await type('Caption (optional)', 'New words');
  await tap('Save');
  await page().findByRole('alert');
  await fireEvent.click(audience('Close friends'));
  await type('Caption (optional)', 'Caption mine');
  await tap('Save');
  await title('Feed');
  expect(real).toMatchObject({ caption: 'Caption mine', visibility: 'CLOSE_FRIENDS' });
});

test('a chosen audience is named also when it is the one that was read', async () => {
  const app = await editMine({ post_update: () => mine });
  await fireEvent.click(audience('Friends'));
  await fireEvent.click(audience('Close friends'));
  await tap('Save');
  await title('Feed');
  expect(app.asked('post_update')).toEqual([
    { postId: 'mine', ...first, caption: null, visibility: 'CLOSE_FRIENDS' },
  ]);
});

test('an edit is not called saved when the server has another audience', async () => {
  const app = await editMine({ post_update: () => ({ ...mine, visibility: 'FRIENDS' }) });
  await fireEvent.click(audience('Only me'));
  await tap('Save');
  expect(await page().findByRole('alert')).toHaveTextContent('Visible to your friends');
  await title('Edit post');
  expect(screen.queryByText('Saved')).toBeNull();
  expect(audience('Only me')).toBeChecked();
  app.replace({ post_update: () => ({ ...mine, visibility: 'ONLY_ME' }) });
  await tap('Save');
  await title('Feed');
  expect(app.asked('post_update').at(-1)).toMatchObject({ visibility: 'ONLY_ME' });
});

test('an audience that another phone changed during the edit is shown, not replaced', async () => {
  const app = await editMine({ post_update: () => ({ ...mine, visibility: 'ONLY_ME' }) });
  await type('Caption (optional)', 'New words');
  await tap('Save');
  expect(await page().findByRole('alert')).toHaveTextContent('Visible only to you');
  expect(audience('Only me')).toBeChecked();
  expect(app.asked('post_update')).toEqual([
    { postId: 'mine', ...first, caption: 'New words', visibility: null },
  ]);
});

test('a post whose change was not confirmed does not show its old audience as certain', async () => {
  const app = await editMine({});
  app.replace({ post_update: () => fail('OFFLINE'), post_get: () => fail('OFFLINE') });
  await fireEvent.click(audience('Friends'));
  await tap('Save');
  await page().findByRole('alert');
  goBack();
  await title('Feed');
  expect(page().queryByText('Visible to your close friends')).toBeNull();
  expect(page().getByText(/Who can see this post is not confirmed/)).toBeInTheDocument();
  app.replace({ feed_list: () => feed([{ ...mine, visibility: 'FRIENDS' }]) });
  await tap('Refresh');
  expect(await page().findByText('Visible to your friends')).toBeInTheDocument();
});

test('a reaction whose answer was lost is read again', async () => {
  await open('SIGNED_IN', {
    feed_list: () => feed([post('p1')]),
    reaction_set: () => fail('OFFLINE'),
    post_get: () => post('p1', { myReaction: 'FIRE' }),
  });
  await tap('On fire, 0');
  await page().findByRole('alert');
  await waitFor(async () => expect(await button('On fire, 0')).toHaveAttribute('aria-pressed', 'true'));
});

test('a new action removes the message and the error of the one before', async () => {
  const app = await open('SIGNED_IN', {
    feed_list: () => feed([mine]),
    post_delete: () => fail('RATE_LIMITED'),
    reaction_set: ({ kind }) => ({ ...mine, myReaction: kind }),
  });
  await tap('Actions for the post by An Example');
  await answer('Delete');
  await waitFor(() => expect(screen.getByText('Delete this post?')).toBeInTheDocument());
  await answer('Delete');
  await page().findByRole('alert');
  notice.show('Post hidden.');
  await screen.findByText('Post hidden.');
  await tap('On fire, 0');
  await waitFor(() => expect(app.asked('reaction_set')).toHaveLength(1));
  await waitFor(() => expect(page().queryByRole('alert')).toBeNull());
  expect(screen.queryByText('Post hidden.')).toBeNull();
});

test('what a screen reads by itself leaves the message', async () => {
  const app = await open('SIGNED_IN');
  await waitFor(() => expect(app.asked('post_pending')).toHaveLength(1));
  notice.show('Saved');
  await tap('Refresh');
  await waitFor(() => expect(app.asked('post_pending')).toHaveLength(2));
  expect(await screen.findByText('Saved')).toBeInTheDocument();
});

test('a broken picture is hidden while it is tried again', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  try {
    render(Picture, { ...picture, src: 'http://media.localhost/post/p1/m1' });
    expect(screen.getByAltText('A hill')).not.toHaveClass('opacity-0');
    await fireEvent.error(screen.getByAltText('A hill'));
    expect(screen.getByAltText('A hill')).toHaveClass('opacity-0');
    await vi.advanceTimersByTimeAsync(1000);
    await fireEvent.load(screen.getByAltText('A hill'));
    expect(screen.getByAltText('A hill')).not.toHaveClass('opacity-0');
  } finally {
    vi.useRealTimers();
  }
});

test('the picture of an unsent post is tried again', async () => {
  await open('SIGNED_IN', { post_pending: () => [pending] });
  const first = await page().findByAltText('Photo in the unsent post');
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  try {
    await fireEvent.error(first);
    await vi.advanceTimersByTimeAsync(1000);
    expect(page().getByAltText('Photo in the unsent post')).not.toBe(first);
  } finally {
    vi.useRealTimers();
  }
});

test('a default audience that is not confirmed is not used for a new post', async () => {
  const app = await open('SIGNED_IN', {
    profile_me: () => own({ defaultVisibility: 'FRIENDS' }),
  });
  await tab('Profile');
  await tap('Settings');
  await waitFor(() => expect(page().getByRole('radio', { name: 'Friends' })).toBeChecked());
  app.replace({
    profile_update: () => fail('OFFLINE'),
    profile_me: () => own({ defaultVisibility: 'FRIENDS' }, 1),
  });
  await fireEvent.click(page().getByRole('radio', { name: 'Only me' }));
  await page().findByRole('alert');
  goBack();
  await title('Profile');
  await tab('Feed');
  await title('Feed');
  await tap('Share a photo');
  expect(await page().findByText('Only you will see this post.')).toBeInTheDocument();
});

/** One's own post on a server that other phones change too. */
async function editShared(visibility: PostVisibility, handlers: Parameters<typeof open>[1] = {}) {
  const shared = new Shared(post('mine', { author: an, visibility }));
  const app = await open('SIGNED_IN', {
    feed_list: () => feed([shared.now]),
    post_get: () => shared.now,
    post_update: shared.change,
    ...handlers,
  });
  const edit = async () => {
    await tap('Actions for the post by An Example');
    await answer('Edit');
    await title('Edit post');
    await button('Save');
  };
  await edit();
  return { shared, app, edit };
}
const soon = () => new Promise((resolve) => setTimeout(resolve, 20));

test.each(['OFFLINE', 'VALIDATION', 'RATE_LIMITED'] as const)(
  'trying a caption again after %s never widens a post that another phone narrowed',
  async (code) => {
    const { shared, app } = await editShared('FRIENDS', { post_update: () => fail(code) });
    await type('Caption (optional)', 'New words');
    await tap('Save');
    await page().findByRole('alert');
    shared.elsewhere({ visibility: 'ONLY_ME' });
    app.replace({ post_update: shared.change });
    await tap('Save');
    // The words are saved, because nobody else changed them. The person learns the real audience.
    expect(await page().findByText(/has another audience than the one you saw/)).toHaveTextContent(
      'Visible only to you',
    );
    expect(audience('Only me')).toBeChecked();
    expect(shared.now).toMatchObject({ caption: 'New words', visibility: 'ONLY_ME' });
    expect(app.asked('post_update')).toEqual(
      [1, 2].map(() => ({ postId: 'mine', ...first, caption: 'New words', visibility: null })),
    );
  },
);

test('an older slow edit that arrives after a newer one changes nothing and is reported', async () => {
  const { shared, app, edit } = await editShared('ONLY_ME');
  const slow = later<null>();
  app.replace({ post_update: (request) => slow.answer.then(() => shared.change(request)) });
  await fireEvent.click(audience('Friends'));
  await tap('Save');
  goBack();
  await title('Feed');
  app.replace({ post_update: shared.change });
  await edit();
  await fireEvent.click(audience('Friends'));
  await fireEvent.click(audience('Only me'));
  await tap('Save');
  await title('Feed');
  slow.arrive(null);
  expect(await screen.findByText(/An earlier change was not saved/)).toBeInTheDocument();
  expect(shared.now.visibility).toBe('ONLY_ME');
  expect(await page().findByText('Visible only to you')).toBeInTheDocument();
});

test('an audience that was chosen before a conflict has to be chosen again', async () => {
  const { shared, app } = await editShared('CLOSE_FRIENDS');
  shared.elsewhere({ visibility: 'ONLY_ME', caption: 'Words of the other phone' });
  await fireEvent.click(audience('Friends'));
  await type('Caption (optional)', 'New words');
  await tap('Save');
  expect(await page().findByText('Choose again who can see it.')).toBeInTheDocument();
  expect(page().getByText('Visible only to you')).toBeInTheDocument();
  expect(page().getByText('Saved words: “Words of the other phone”')).toBeInTheDocument();
  expect(
    page()
      .getAllByRole('radio')
      .filter((radio) => (radio as HTMLInputElement).checked),
  ).toEqual([]);
  // Without a choice nothing is sent.
  await tap('Save');
  await soon();
  expect(app.asked('post_update')).toHaveLength(1);
  await fireEvent.click(audience('Friends'));
  await tap('Save');
  await title('Feed');
  expect(shared.now).toMatchObject({ caption: 'New words', visibility: 'FRIENDS' });
});

test('words that nobody changed here follow the other phone', async () => {
  const { shared, app } = await editShared('CLOSE_FRIENDS');
  shared.elsewhere({ caption: 'Words of the other phone', visibility: 'ONLY_ME' });
  await fireEvent.click(audience('Friends'));
  await tap('Save');
  await page().findByText('Choose again who can see it.');
  expect(page().getByLabelText('Caption (optional)')).toHaveValue('Words of the other phone');
  await fireEvent.click(audience('Only me'));
  await tap('Save');
  await title('Feed');
  expect(app.asked('post_update').at(-1)).toMatchObject({ caption: null, visibility: 'ONLY_ME' });
});

test('new words of another phone do not stand in the way of another audience', async () => {
  const { shared } = await editShared('CLOSE_FRIENDS');
  shared.elsewhere({ caption: 'Words of the other phone' });
  await fireEvent.click(audience('Friends'));
  await tap('Save');
  await title('Feed');
  expect(shared.now).toMatchObject({ caption: 'Words of the other phone', visibility: 'FRIENDS' });
});

test('when only the words had changed, the chosen audience stays chosen', async () => {
  const { shared } = await editShared('CLOSE_FRIENDS');
  shared.elsewhere({ caption: 'Words of the other phone' });
  await fireEvent.click(audience('Friends'));
  await type('Caption (optional)', 'New words');
  await tap('Save');
  expect(await page().findByText('Saved words: “Words of the other phone”')).toBeInTheDocument();
  expect(audience('Friends')).toBeChecked();
  expect(shared.now.visibility).toBe('CLOSE_FRIENDS');
  await tap('Save');
  await title('Feed');
  expect(shared.now).toMatchObject({ caption: 'New words', visibility: 'FRIENDS' });
});

test('new words do not cancel a slow choice of a smaller audience', async () => {
  const { shared, app, edit } = await editShared('FRIENDS');
  const slow = later<null>();
  app.replace({ post_update: (request) => slow.answer.then(() => shared.change(request)) });
  await fireEvent.click(audience('Only me'));
  await tap('Save');
  goBack();
  await title('Feed');
  // Rust leaves the audience out while the choice is on its way.
  const unknown = () => ({ ...shared.now, visibility: null });
  app.replace({
    post_get: unknown,
    post_update: (request) => {
      shared.change(request);
      return unknown();
    },
  });
  await edit();
  expect(page().getByText(/Who can see this post is not confirmed/)).toBeInTheDocument();
  expect(page().queryByRole('radio', { checked: true })).toBeNull();
  await type('Caption (optional)', 'New words');
  await tap('Save');
  await title('Feed');
  expect(await page().findByText(/Who can see this post is not confirmed/)).toBeInTheDocument();
  app.replace({ post_get: () => shared.now });
  slow.arrive(null);
  expect(await page().findByText('Visible only to you')).toBeInTheDocument();
  expect(shared.now).toMatchObject({ caption: 'New words', visibility: 'ONLY_ME' });
  expect(screen.queryByText(/An earlier change was not saved/)).toBeNull();
});

test('a wider audience that was lost can be saved again with one tap', async () => {
  const { shared, app } = await editShared('ONLY_ME');
  app.replace({
    post_update: () => {
      // Rust sent the stored audience again, so that the lost request can do nothing.
      shared.elsewhere({ visibility: 'ONLY_ME' });
      return fail('OFFLINE');
    },
  });
  await fireEvent.click(audience('Friends'));
  await tap('Save');
  await page().findByRole('alert');
  app.replace({ post_update: shared.change });
  await tap('Save');
  await title('Feed');
  expect(shared.now.visibility).toBe('FRIENDS');
});

test('after a lost answer the same edit succeeds, and another one asks again', async () => {
  const lost = (request: UpdatePostRequest) => {
    shared.change(request);
    return fail('OFFLINE');
  };
  const { shared, app, edit } = await editShared('FRIENDS');
  app.replace({ post_update: lost });
  await fireEvent.click(audience('Only me'));
  await tap('Save');
  await page().findByRole('alert');
  app.replace({ post_update: shared.change });
  await tap('Save');
  await title('Feed');
  expect(shared.now.visibility).toBe('ONLY_ME');

  await edit();
  app.replace({ post_update: lost });
  await type('Caption (optional)', 'New words');
  await tap('Save');
  await page().findByRole('alert');
  app.replace({ post_update: shared.change });
  await type('Caption (optional)', 'Caption mine');
  await tap('Save');
  expect(await page().findByText('Saved words: “New words”')).toBeInTheDocument();
  expect(page().getByLabelText('Caption (optional)')).toHaveValue('Caption mine');
  await tap('Save');
  await title('Feed');
  expect(shared.now.caption).toBe('Caption mine');
});

test('when the current post cannot be read after a conflict, saving again asks again', async () => {
  const { shared, app } = await editShared('FRIENDS');
  shared.elsewhere({ visibility: 'ONLY_ME', caption: 'Words of the other phone' });
  app.replace({ post_get: () => fail('OFFLINE') });
  await type('Caption (optional)', 'New words');
  await tap('Save');
  expect(await page().findByRole('alert')).toHaveTextContent('You are offline');
  app.replace({ post_get: () => shared.now });
  await tap('Save');
  expect(await page().findByText(/changed in the meantime/)).toBeInTheDocument();
  expect(shared.now).toMatchObject({ caption: 'Words of the other phone', visibility: 'ONLY_ME' });
});
