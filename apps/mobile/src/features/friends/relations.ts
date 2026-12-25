import type { Action } from '../../lib/action.svelte';
import { t } from '../../lib/i18n';
import { call, type Relationship, type UserCard } from '../../lib/ipc';
import { notice } from '../../lib/notice.svelte';
import { people } from '../../lib/people.svelte';
import { router } from '../../lib/router.svelte';

/** Runs one change. Lists read the real state again, also after an unclear result. */
export async function change(
  action: Action,
  work: () => Promise<Relationship>,
): Promise<Relationship | undefined> {
  let result: Relationship | undefined;
  // "You are now friends" must not stay after a block.
  notice.clear();
  await action.run(async () => {
    result = await work();
  });
  people.changed();
  await router.refocus();
  return result;
}

export async function respond(action: Action, user: UserCard, accept: boolean) {
  const result = await change(action, () => call('friends_respond', { userId: user.id, accept }));
  if (result?.kind === 'FRIEND') notice.show(t('person.nowFriends', { name: user.displayName }));
  return result;
}

export async function unblock(action: Action, user: UserCard) {
  const title = t('person.unblock.title', { name: user.displayName });
  if (!(await router.confirm(title, [t('person.unblock.text')], t('person.unblock')))) return undefined;
  return change(action, () => call('friends_set_blocked', { userId: user.id, on: false }));
}
