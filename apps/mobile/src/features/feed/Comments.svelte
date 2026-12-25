<script lang="ts">
  import { onMount, untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Avatar from '../../lib/components/Avatar.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import IconButton from '../../lib/components/IconButton.svelte';
  import PagerEnd from '../../lib/components/PagerEnd.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { fieldText } from '../../lib/errors';
  import { formatTime, t } from '../../lib/i18n';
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
  const readPost = () =>
    call('post_get', { postId }).then(
      (post) => posts.keep(post),
      () => undefined,
    );

  const send = () =>
    sending.run(async () => {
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
    // Needed only to leave out reporting oneself.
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
          <p class="font-bold">{name}</p>
          <p class="whitespace-pre-line">{comment.body}</p>
          <p class="text-sm text-muted">{formatTime(comment.createdAtMs)}</p>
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
    <Field label={t('comments.label')} bind:value={body} error={fieldText(sending.error, 'body')} multiline />
    <Button kind="primary" type="submit" busy={sending.busy}>{t('comments.send')}</Button>
  </Form>
</Section>
