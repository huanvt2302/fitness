<script lang="ts">
  import { untrack } from 'svelte';

  import Section from '../../lib/components/Section.svelte';
  import { t, type MessageKey } from '../../lib/i18n';
  import { call, type Post } from '../../lib/ipc';
  import { Pager } from '../../lib/pager.svelte';
  import { posts } from '../../lib/posts.svelte';
  import { followUnsent } from '../feed/follow.svelte';
  import PostList from '../feed/PostList.svelte';

  type Props = { userId: string; title?: MessageKey; empty?: MessageKey };
  let { userId, title = 'person.posts', empty = 'person.posts.empty' }: Props = $props();

  const pager = new Pager<Post>(
    async (cursor) => {
      const asked = posts.ask();
      const page = await call('post_list', { userId, cursor });
      page.items.forEach((post) => posts.keep(post, asked));
      return page;
    },
    (post) => post.id,
  );
  const none = $derived(pager.loaded && !pager.cursor && !posts.visible(pager.items, false).length);

  followUnsent();
  $effect(() => {
    void [posts.version, posts.published];
    untrack(() => void pager.reload());
  });
</script>

<Section title={t(title)}>
  {#if none}<p class="text-muted">{t(empty)}</p>{/if}
  <PostList {pager} />
</Section>
