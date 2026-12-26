<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Avatar from '../../lib/components/Avatar.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import IconButton from '../../lib/components/IconButton.svelte';
  import { formatTime, plural, t } from '../../lib/i18n';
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

<article aria-label="{name}, {formatTime(post.publishedAtMs)}" class="overflow-hidden card">
  <div class="flex items-center gap-1 py-2 pr-2 pl-4">
    <button
      type="button"
      class="flex min-h-12 min-w-0 flex-1 items-center gap-3 text-left"
      onclick={() => router.push({ name: 'person', id: post.author.id })}
    >
      <Avatar user={post.author} />
      <span class="min-w-0">
        <span class="block font-semibold">{name}</span>
        <span class="block text-sm text-muted">{formatTime(post.publishedAtMs)}</span>
      </span>
    </button>
    <IconButton
      icon="more"
      label={t('post.actions', { name })}
      busy={action.busy}
      onclick={() => void openPostMenu(post, action)}
    />
  </div>
  {#each post.media as media (media.mediaId)}
    <div class="mx-2 overflow-hidden rounded-tile">
      <Picture
        src={postPicture(post.id, media.mediaId)}
        width={media.width}
        height={media.height}
        alt={t('post.picture', { name })}
        {offline}
      />
    </div>
  {/each}
  <div class="flex flex-col gap-3 p-4">
    {#if post.caption}<p class="whitespace-pre-line">{post.caption}</p>{/if}
    {#if post.privacyRevision !== null}
      <p class="flex gap-2 text-sm text-muted">
        <Icon name="lock" size={18} /><span class="min-w-0">
          {t(`post.audience.${(!unsure && post.visibility) || 'unsure'}`, {
            group: groupName(post.group?.name),
          })}
        </span>
      </p>
    {:else if unsure}
      <p class="text-sm text-muted">{t('post.unsure')}</p>
    {:else if post.group}
      <p class="flex gap-2 text-sm text-muted">
        <Icon name="friends" size={18} /><span class="min-w-0">
          {t('post.inGroup', { group: groupName(post.group.name) })}
        </span>
      </p>
    {/if}
    <Reactions {post} action={reacting} />
    <ErrorBox error={action.error ?? reacting.error} />
    {#if !alone}
      <button
        type="button"
        class="-mb-2 flex min-h-12 items-center gap-2 self-start font-semibold text-accent-ink"
        onclick={() => router.push({ name: 'post', id: post.id })}
      >
        <Icon name="comment" size={22} />{plural('post.comments', post.commentCount)}
      </button>
    {/if}
  </div>
</article>
