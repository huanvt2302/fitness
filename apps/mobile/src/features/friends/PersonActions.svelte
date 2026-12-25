<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Switch from '../../lib/components/Switch.svelte';
  import { t } from '../../lib/i18n';
  import { call, type Relationship, type UserCard } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { change, respond, unblock } from './relations';

  type Props = {
    user: UserCard;
    relationship: Relationship;
    /** `relationship` may be out of date, so only what is right in every case is offered. */
    unsure: boolean;
    /** Without a relationship when the change failed, perhaps only on the way back. */
    changed: (relationship?: Relationship) => Promise<void>;
  };
  let { user, relationship, unsure, changed }: Props = $props();

  const action = new Action();
  const userId = $derived(user.id);
  const kind = $derived(relationship.kind);

  async function apply(work: Promise<Relationship | undefined>) {
    const result = await work;
    if (!result && !action.error) return;
    await changed(result);
    await router.refocus();
  }

  const ask = () => apply(change(action, () => call('friends_request', { userId })));
  const cancel = () => apply(change(action, () => call('friends_cancel', { userId })));
  const setClose = (on: boolean) => apply(change(action, () => call('friends_set_close', { userId, on })));

  async function confirmed(what: 'remove' | 'block', more: string, work: () => Promise<Relationship>) {
    const title = t(`person.${what}.title`, { name: user.displayName });
    if (await router.confirm(title, [t(`person.${what}.text`), more], t(`person.${what}`))) {
      await apply(change(action, work));
    }
  }

  const remove = () =>
    confirmed('remove', t('person.remove.groups'), () => call('friends_remove', { userId }));
  const block = () =>
    confirmed('block', t('block.groups'), () => call('friends_set_blocked', { userId, on: true }));
</script>

{#if kind !== 'MYSELF'}
  <div class="flex flex-col gap-3">
    <ErrorBox error={action.error} />
    {#if unsure && kind !== 'FRIEND'}
      <!-- Nothing until the server has answered. -->
    {:else if kind === 'NONE'}
      <Button kind="primary" icon="friends" busy={action.busy} onclick={ask}>{t('person.add')}</Button>
    {:else if kind === 'REQUEST_SENT'}
      <Button busy={action.busy} onclick={cancel}>{t('person.cancel')}</Button>
    {:else if kind === 'REQUEST_RECEIVED'}
      <Button kind="primary" busy={action.busy} onclick={() => apply(respond(action, user, true))}>
        {t('person.accept')}
      </Button>
      <Button busy={action.busy} onclick={() => apply(respond(action, user, false))}>
        {t('person.decline')}
      </Button>
      <p class="text-sm text-muted">{t('person.decline.note')}</p>
    {:else if kind === 'FRIEND'}
      <Switch
        label={t('person.close')}
        hint={t('person.close.hint')}
        on={unsure ? undefined : relationship.isCloseFriend}
        busy={action.busy}
        onchange={setClose}
      />
      {#if !unsure}
        <Button busy={action.busy} onclick={remove}>{t('person.remove')}</Button>
      {/if}
    {:else}
      <Button busy={action.busy} onclick={() => apply(unblock(action, user))}>{t('person.unblock')}</Button>
    {/if}
    <div class="flex flex-wrap justify-center">
      {#if kind !== 'BLOCKED' || unsure}
        <Button kind="quiet" busy={action.busy} onclick={block}>{t('person.block')}</Button>
      {/if}
      <Button kind="quiet" onclick={() => router.push({ name: 'report', kind: 'USER', id: userId })}>
        {t('person.report')}
      </Button>
    </div>
  </div>
{/if}
