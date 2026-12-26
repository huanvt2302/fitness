<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import IconButton from '../../lib/components/IconButton.svelte';
  import SavedNote from '../../lib/components/SavedNote.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { t } from '../../lib/i18n';
  import { call, type Post } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { Pager } from '../../lib/pager.svelte';
  import { people } from '../../lib/people.svelte';
  import { posts } from '../../lib/posts.svelte';
  import { router } from '../../lib/router.svelte';
  import Bell from '../notifications/Bell.svelte';
  import PendingPosts from './PendingPosts.svelte';
  import PostList from './PostList.svelte';

  /** After a longer break the feed is read again, because access may have changed. */
  const STALE_MS = 5 * 60_000;

  let savedAtMs = $state<number | null>(null);
  let leftAt = 0;
  const waiting = new Action();

  const pager = new Pager<Post>(
    async (cursor) => {
      const asked = posts.ask();
      const feed = await call('feed_list', { cursor });
      savedAtMs = feed.savedAtMs;
      for (const post of feed.items) {
        if (feed.savedAtMs === null) posts.keep(post, asked);
        else posts.keepSaved(post);
      }
      return feed;
    },
    (post) => post.id,
  );

  const empty = $derived(pager.loaded && !pager.cursor && !posts.visible(pager.items, true).length);

  /** A change that is reported during a check needs another check. */
  const loadPending = () =>
    waiting.readLast(async () => {
      const gone = await posts.loadPending();
      if (!gone.length) return;
      await pager.reload();
      if (pager.items.some((post) => gone.includes(post.id))) notice.show(t('pending.published'));
    });

  function refresh() {
    void pager.reload();
    void loadPending();
  }

  function visibilityChanged() {
    if (document.hidden) leftAt = Date.now();
    else if (Date.now() - leftAt > STALE_MS) refresh();
    else void loadPending();
  }

  $effect(() => {
    void [posts.version, people.version];
    untrack(refresh);
  });

  $effect(() => {
    if (posts.reports) untrack(() => void loadPending());
  });
</script>

<svelte:document onvisibilitychange={visibilityChanged} />

<Screen title={t('feed.title')} back={false}>
  {#snippet actions()}
    <Bell />
    <IconButton
      icon="friends"
      label={t('friends.title')}
      onclick={() => void router.push({ name: 'friends' })}
    />
    <IconButton icon="refresh" label={t('app.refresh')} busy={pager.busy} onclick={refresh} />
  {/snippet}
  <Button kind="primary" icon="photo" onclick={() => router.push({ name: 'compose' })}>
    {t('compose.open')}
  </Button>
  <SavedNote {savedAtMs} />
  <PendingPosts />
  {#if empty}
    <Empty text={t('feed.empty')}>
      <Button icon="search" onclick={() => router.push({ name: 'search' })}>{t('friends.find')}</Button>
    </Empty>
  {/if}
  <PostList {pager} inFeed offline={savedAtMs !== null} />
  {#if pager.items.length > 3 && !pager.cursor && !pager.error}
    <p class="text-center text-sm text-muted">{t('feed.end')}</p>
  {/if}
</Screen>
