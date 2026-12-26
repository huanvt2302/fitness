<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Avatar from '../../lib/components/Avatar.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import IconButton from '../../lib/components/IconButton.svelte';
  import { formatAgo, formatNumber, formatTime, plural, t } from '../../lib/i18n';
  import type { Post } from '../../lib/ipc';
  import { postPicture } from '../../lib/pictures';
  import { router } from '../../lib/router.svelte';
  import { posts } from '../../lib/posts.svelte';
  import { groupName } from '../groups/texts';
  import Picture from './Picture.svelte';
  import { dropMissing, openPostMenu } from './postActions';
  import Reactions from './Reactions.svelte';

  /** `alone`: the post has its own screen, with the comments below it. */
  let { post, offline = false, alone = false }: { post: Post; offline?: boolean; alone?: boolean } = $props();

  const action = new Action();
  const reacting = new Action();
  const name = $derived(post.author.displayName);
  const unsure = $derived(posts.isUnsure(post.id));

  // Only the error of the last action stays.
  $effect(() => {
    if (action.busy) reacting.error = undefined;
  });
  $effect(() => {
    if (reacting.busy) action.error = undefined;
  });
  $effect(() => {
    const error = action.error ?? reacting.error;
    untrack(() => dropMissing(post.id, error));
  });
</script>

<!-- From edge to edge on a phone, so that the picture is as large as it can be. -->
<article
  aria-label="{name}, {formatTime(post.publishedAtMs)}"
  class="-mx-4 overflow-hidden bg-surface py-1 shadow-card sm:mx-0 sm:rounded-card"
>
  <div class="flex items-center gap-1 py-1 pr-2 pl-4">
    <button
      type="button"
      class="flex min-h-12 min-w-0 flex-1 items-center gap-3 text-left"
      onclick={() => router.push({ name: 'person', id: post.author.id })}
    >
      <Avatar user={post.author} size={40} />
      <span class="min-w-0">
        <span class="block leading-tight font-semibold">{name}</span>
        <span class="block text-sm text-muted">{formatAgo(post.publishedAtMs)}</span>
      </span>
    </button>
    <IconButton
      icon="more"
      label={t('post.actions', { name })}
      busy={action.busy}
      onclick={() => void openPostMenu(post, action)}
    />
  </div>
  {#if post.caption}<p class="px-4 pt-1 pb-3 whitespace-pre-line">{post.caption}</p>{/if}
  {#each post.media as media (media.mediaId)}
    <Picture
      src={postPicture(post.id, media.mediaId)}
      width={media.width}
      height={media.height}
      alt={t('post.picture', { name })}
      {offline}
    />
  {/each}
  <div class="flex flex-wrap items-center justify-between gap-x-2 px-2 pt-1">
    <Reactions {post} action={reacting} />
    {#if !alone}
      <button
        type="button"
        class="flex min-h-12 min-w-12 press items-center justify-center gap-1.5 rounded-full px-3"
        aria-label={plural('post.comments', post.commentCount)}
        onclick={() => router.push({ name: 'post', id: post.id })}
      >
        <Icon name="comment" />
        {#if post.commentCount}<span class="font-medium">{formatNumber(post.commentCount)}</span>{/if}
      </button>
    {/if}
  </div>
  <div class="flex flex-col gap-3 px-4 pb-2 empty:hidden">
    {#if post.privacyRevision !== null}
      <p class="flex gap-1.5 text-sm text-muted">
        <Icon name="lock" size={16} /><span class="min-w-0">
          {t(`post.audience.${(!unsure && post.visibility) || 'unsure'}`, {
            group: groupName(post.group?.name),
          })}
        </span>
      </p>
    {:else if unsure}
      <p class="text-sm text-muted">{t('post.unsure')}</p>
    {:else if post.group}
      <p class="flex gap-1.5 text-sm text-muted">
        <Icon name="friends" size={16} /><span class="min-w-0">
          {t('post.inGroup', { group: groupName(post.group.name) })}
        </span>
      </p>
    {/if}
    <ErrorBox error={action.error ?? reacting.error} />
  </div>
</article>
