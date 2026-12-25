<script lang="ts">
  import PagerEnd from '../../lib/components/PagerEnd.svelte';
  import type { Post } from '../../lib/ipc';
  import type { Pager } from '../../lib/pager.svelte';
  import { posts } from '../../lib/posts.svelte';
  import PostCard from './PostCard.svelte';

  type Props = { pager: Pager<Post>; inFeed?: boolean; offline?: boolean };
  let { pager, inFeed = false, offline = false }: Props = $props();
</script>

<div class="flex flex-col gap-5" aria-busy={pager.busy}>
  {#each posts.visible(pager.items, inFeed) as post (post.id)}
    <PostCard {post} {offline} />
  {/each}
  <PagerEnd {pager} />
</div>
