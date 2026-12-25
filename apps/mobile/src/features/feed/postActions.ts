import { Action } from '../../lib/action.svelte';
import { describe } from '../../lib/errors';
import { t } from '../../lib/i18n';
import { call, type IpcError, type Post } from '../../lib/ipc';
import { notice } from '../../lib/notice.svelte';
import { posts } from '../../lib/posts.svelte';
import { router, type Choice } from '../../lib/router.svelte';

/** The menu of one post. Only its author receives the revisions, so that is how the author is known. */
export async function openPostMenu(post: Post, action: Action) {
  const choices: Choice[] =
    post.privacyRevision !== null
      ? [
          { value: 'edit', label: t('post.edit') },
          { value: 'delete', label: t('post.delete'), danger: true },
        ]
      : [
          { value: 'hide', label: t('post.hide') },
          { value: 'report', label: t('post.report') },
        ];
  const chosen = await router.ask({
    title: t('post.actions', { name: post.author.displayName }),
    text: [],
    choices,
  });
  if (chosen === 'edit') await router.push({ name: 'edit-post', id: post.id });
  if (chosen === 'report') await router.push({ name: 'report', kind: 'POST', id: post.id });
  if (chosen === 'hide') await hide(post, action);
  if (chosen === 'delete') await remove(post, action);
}

async function remove(post: Post, action: Action) {
  if (!(await router.confirm(t('post.delete.title'), [t('post.delete.text')], t('post.delete')))) return;
  const done = await action.run(async () => {
    await call('post_delete', { postId: post.id });
    notice.show(t('post.deleted'));
  });
  if (done) await leave(post.id);
}

async function hide(post: Post, action: Action) {
  const done = await action.run(async () => {
    await call('post_set_hidden', { postId: post.id, on: true });
    posts.hide(post.id, true);
    notice.show(t('post.hidden'), { label: t('app.undo'), run: () => void unhide(post.id) });
  });
  if (!done) return;
  await leaveScreen(post.id);
  await router.refocus();
}

async function unhide(postId: string) {
  const action = new Action();
  await action.run(async () => {
    await call('post_set_hidden', { postId, on: false });
    posts.hide(postId, false);
    // The feed may have been read again without the post.
    posts.changed();
  });
  if (action.error) notice.show(describe(action.error));
}

/** A post that is gone leaves every open list. Answers whether that was the reason of the error. */
export function dropMissing(postId: string, error: IpcError | undefined): boolean {
  if (error?.code !== 'NOT_FOUND') return false;
  posts.remove(postId);
  notice.show(t('post.gone'));
  void leaveScreen(postId);
  return true;
}

async function leave(postId: string) {
  await leaveScreen(postId);
  posts.remove(postId);
  await router.refocus();
}

async function leaveScreen(postId: string) {
  const { route } = router.screen;
  if (route.name === 'post' && route.id === postId) await router.back();
}
