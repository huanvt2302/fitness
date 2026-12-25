<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { t } from '../../lib/i18n';
  import { posts } from '../../lib/posts.svelte';
  import Comments from './Comments.svelte';
  import PostCard from './PostCard.svelte';

  let { id }: { id: string } = $props();

  const action = new Action();
  const post = $derived(posts.get(id));
  const gone = $derived(action.error?.code === 'NOT_FOUND' || posts.isGone(id));

  async function load() {
    await action.readLast(async () => void (await posts.load(id)));
    if (action.error?.code === 'NOT_FOUND') posts.remove(id);
  }

  /** Also after a change on a screen above, which can end the access to this post. */
  $effect(() => {
    void posts.version;
    untrack(() => void load());
  });
</script>

<Screen title={t('post.title')}>
  {#if gone}
    <p role="alert">{t('post.gone')}</p>
  {:else}
    <ErrorBox error={action.error} retry={load} busy={action.busy} />
    {#if post}
      <PostCard {post} offline={action.error?.code === 'OFFLINE'} alone />
      <Comments postId={id} />
    {:else if action.busy}
      <Loading />
    {/if}
  {/if}
</Screen>
