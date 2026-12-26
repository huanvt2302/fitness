<script lang="ts">
  import { onMount, untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Avatar from '../../lib/components/Avatar.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import IconButton from '../../lib/components/IconButton.svelte';
  import PagerEnd from '../../lib/components/PagerEnd.svelte';
  import Section from '../../lib/components/Section.svelte';
  import Spinner from '../../lib/components/Spinner.svelte';
  import { fieldText } from '../../lib/errors';
  import { formatAgo, t } from '../../lib/i18n';
  import { call, type Comment } from '../../lib/ipc';
  import { me } from '../../lib/me.svelte';
  import { notice } from '../../lib/notice.svelte';
  import { Pager } from '../../lib/pager.svelte';
  import { posts } from '../../lib/posts.svelte';
  import { router, type Choice } from '../../lib/router.svelte';
  import { dropMissing } from './postActions';

  let { postId }: { postId: string } = $props();

  const sending = new Action();
  const deleting = new Action();
  let body = $state('');
  let sent = $state.raw<Comment[]>([]);
  let removed = $state.raw<string[]>([]);

  const pager = new Pager<Comment>(
    (cursor) => call('comment_list', { postId, cursor }),
    (comment) => comment.id,
  );
  /** A new comment stays at the end until its page has been read. */
  const list = $derived(
    [...pager.items, ...sent.filter(({ id }) => !pager.items.some((item) => item.id === id))].filter(
      ({ id }) => !removed.includes(id),
    ),
  );

  /** The post is read again, so nothing is counted here. The change itself has already worked. */
  const readPost = () => posts.load(postId).catch(() => undefined);

  const send = () =>
    sending.run(async () => {
      deleting.error = undefined;
      const comment = await call('comment_create', { postId, body });
      sent = [...sent, comment];
      body = '';
      notice.show(t('comments.sent'));
      await readPost();
    });

  async function remove(commentId: string) {
    const text = [t('comments.delete.text')];
    if (!(await router.confirm(t('comments.delete.title'), text, t('comments.delete')))) return;
    const done = await deleting.run(() => call('comment_delete', { commentId }).then(() => undefined));
    // Someone may have deleted it already, which is what the person wanted.
    if (!done && deleting.error?.code !== 'NOT_FOUND') return;
    deleting.error = undefined;
    removed = [...removed, commentId];
    notice.show(t('comments.deleted'));
    await readPost();
    await router.refocus();
  }

  const offlineText = $derived(pager.error?.code === 'OFFLINE' ? t('comments.offline') : undefined);

  async function openMenu(comment: Comment) {
    const choices: Choice[] = [];
    if (comment.canDelete) choices.push({ value: 'delete', label: t('comments.delete'), danger: true });
    if (comment.author.id !== me.profile?.id) choices.push({ value: 'report', label: t('post.report') });
    const title = t('comments.by', { name: comment.author.displayName });
    const chosen = await router.ask({ title, text: [], choices });
    if (chosen === 'delete') await remove(comment.id);
    if (chosen === 'report') await router.push({ name: 'report', kind: 'COMMENT', id: comment.id });
  }

  $effect(() => {
    const error = sending.error;
    untrack(() => dropMissing(postId, error));
  });
  onMount(() => {
    void pager.reload();
    // For the picture beside the field, and to leave out reporting oneself.
    if (!me.profile) void me.load().catch(() => undefined);
  });
</script>

<Section title={t('comments.title')}>
  {#if pager.loaded && !list.length}<p class="text-muted">{t('comments.empty')}</p>{/if}
  <ErrorBox error={deleting.error} />
  <ul class="flex flex-col gap-4">
    {#each list as comment (comment.id)}
      {const name = $derived(comment.author.displayName)}
      <li class="flex gap-3">
        <Avatar user={comment.author} size={36} />
        <div class="min-w-0 flex-1">
          <p class="flex flex-wrap items-baseline gap-x-2">
            <span class="font-semibold">{name}</span>
            <span class="text-sm text-muted">{formatAgo(comment.createdAtMs)}</span>
          </p>
          <p class="whitespace-pre-line">{comment.body}</p>
        </div>
        <IconButton
          icon="more"
          label={t('comments.actions', { name })}
          busy={deleting.busy}
          onclick={() => void openMenu(comment)}
        />
      </li>
    {/each}
  </ul>
  {#if offlineText}
    <ErrorBox error={pager.error} text={offlineText} retry={pager.retry} busy={pager.busy} />
  {:else}
    <PagerEnd {pager} />
  {/if}
  <Form action={sending} shown={['body']} onsubmit={send}>
    <div class="flex items-end gap-2 card p-1.5 pl-3">
      {#if me.profile}<span class="pb-2"><Avatar user={me.profile} size={32} /></span>{/if}
      <div class="min-w-0 flex-1">
        <Field
          label={t('comments.label')}
          placeholder={t('comments.write')}
          bind:value={body}
          error={fieldText(sending.error, 'body')}
          bare
        />
      </div>
      <button
        type="submit"
        class="flex size-12 shrink-0 press items-center justify-center rounded-full bg-primary text-on-primary"
        aria-label={t('comments.send')}
        aria-disabled={sending.busy || undefined}
        onclick={(event) => sending.busy && event.preventDefault()}
      >
        {#if sending.busy}<Spinner />{:else}<Icon name="send" />{/if}
      </button>
    </div>
  </Form>
</Section>
