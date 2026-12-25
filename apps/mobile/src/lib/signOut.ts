import type { Action } from './action.svelte';
import { plural, t } from './i18n';
import { call } from './ipc';
import { router } from './router.svelte';
import { session } from './session.svelte';

/** Without the number the question still says that unsent posts are deleted. Nobody is kept from signing out. */
const countUnsent = () =>
  call('post_pending').then(
    (list) => list.filter((post) => post.state !== 'PUBLISHED').length,
    () => 0,
  );

export async function signOut(action: Action) {
  if (action.busy) return;
  const unsent = await countUnsent();
  const text = [t('signOut.lost'), t('signOut.kept')];
  if (unsent) text.unshift(plural('signOut.unsent', unsent));
  if (!(await router.confirm(t('signOut.title'), text, t('signOut.action')))) return;
  await action.run(async () => {
    await call('auth_sign_out');
    await session.enter('SIGNED_OUT');
  });
}
