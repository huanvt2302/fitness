<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { t, type MessageKey } from '../../lib/i18n';
  import { call, type Person, type UserCard } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import PeopleList from './PeopleList.svelte';
  import { change, unblock } from './relations';

  type Filter = 'SENT' | 'CLOSE_FRIENDS' | 'BLOCKED';
  type Text = {
    title: MessageKey;
    note?: MessageKey;
    empty: MessageKey;
    action: MessageKey;
    run: (user: UserCard) => unknown;
  };
  let { filter }: { filter: Filter } = $props();
  const action = new Action();

  const texts: Record<Filter, Text> = {
    SENT: {
      title: 'friends.sent',
      empty: 'friends.sent.empty',
      action: 'person.cancel',
      run: ({ id }) => change(action, () => call('friends_cancel', { userId: id })),
    },
    CLOSE_FRIENDS: {
      title: 'friends.close',
      note: 'friends.close.note',
      empty: 'friends.close.empty',
      action: 'friends.close.remove',
      run: ({ id }) => change(action, () => call('friends_set_close', { userId: id, on: false })),
    },
    BLOCKED: {
      title: 'blocked.title',
      note: 'blocked.note',
      empty: 'blocked.empty',
      action: 'person.unblock',
      run: (user) => unblock(action, user),
    },
  };
  const text = $derived(texts[filter]);
</script>

<Screen title={t(text.title)}>
  {#if text.note}<p class="text-muted">{t(text.note)}</p>{/if}
  <ErrorBox error={action.error} />
  <PeopleList {filter}>
    {#snippet empty()}<Empty text={t(text.empty)} />{/snippet}
    {#snippet actions({ user }: Person)}
      <Button busy={action.busy} onclick={() => text.run(user)}>{t(text.action)}</Button>
      {#if filter === 'BLOCKED'}
        <Button onclick={() => router.push({ name: 'report', kind: 'USER', id: user.id })}>
          {t('person.report')}
        </Button>
      {/if}
    {/snippet}
  </PeopleList>
</Screen>
