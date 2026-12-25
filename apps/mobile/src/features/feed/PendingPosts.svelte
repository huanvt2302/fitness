<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import Section from '../../lib/components/Section.svelte';
  import SmallPicture from '../../lib/components/SmallPicture.svelte';
  import { t, translateKey } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { draftPicture } from '../../lib/pictures';
  import { posts } from '../../lib/posts.svelte';
  import { router } from '../../lib/router.svelte';
  import { groupName } from '../groups/texts';

  const action = new Action();

  const retry = (postId: string) => action.run(() => posts.setPending(call('post_retry', { postId })));

  async function cancel(postId: string) {
    const text = [t('pending.cancel.text')];
    if (!(await router.confirm(t('pending.cancel.title'), text, t('pending.cancel')))) return;
    await action.run(async () => {
      await call('post_cancel', { postId });
      posts.dropPending(postId);
      await router.refocus();
    });
  }
</script>

{#if posts.pending.length}
  <Section title={t('pending.title')}>
    <ErrorBox error={action.error} />
    <ul class="flex flex-col gap-3">
      {#each posts.pending as post (post.postId)}
        <li class="flex flex-col gap-3 rounded-2xl border border-control bg-surface p-3">
          <div class="flex gap-3">
            <!-- The draft ID is the post ID (R27). -->
            <SmallPicture src={draftPicture(post.postId)} size={72} alt={t('pending.picture')} />
            <div class="min-w-0">
              <p
                role="status"
                class="flex gap-1.5 font-semibold {post.state === 'FAILED' ? 'text-danger-ink' : ''}"
              >
                <Icon name={post.state === 'FAILED' ? 'alert' : 'wait'} size={20} />{t(
                  `pending.${post.state}`,
                )}
              </p>
              {#if post.errorKey}<p class="text-sm">{translateKey(post.errorKey)}</p>{/if}
              <p class="text-sm text-muted">
                {t(`post.audience.${post.visibility}`, { group: groupName(post.group?.name) })}
              </p>
              {#if post.caption}<p class="line-clamp-2 text-sm">{post.caption}</p>{/if}
            </div>
          </div>
          <div class="flex flex-wrap gap-2 *:flex-auto">
            {#if post.state === 'FAILED'}
              <Button kind="primary" busy={action.busy} onclick={() => retry(post.postId)}>
                {t('app.retry')}
              </Button>
            {/if}
            <Button busy={action.busy} onclick={() => cancel(post.postId)}>{t('pending.cancel')}</Button>
          </div>
        </li>
      {/each}
    </ul>
  </Section>
{/if}
