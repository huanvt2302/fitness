<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import IconButton from '../../lib/components/IconButton.svelte';
  import LinkRows from '../../lib/components/LinkRows.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import SavedNote from '../../lib/components/SavedNote.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { groups } from '../../lib/groups.svelte';
  import { plural, t } from '../../lib/i18n';
  import { call, type GroupInvite } from '../../lib/ipc';
  import { people } from '../../lib/people.svelte';
  import { router } from '../../lib/router.svelte';
  import { groupName } from './texts';

  const loading = new Action();
  const action = new Action();
  const load = () => loading.readLast(() => groups.loadList());
  const online = $derived(groups.view?.savedAtMs === null);

  async function respond({ id }: GroupInvite, accept: boolean) {
    await action.run(async () => {
      await call('group_answer', { groupId: id, accept });
      if (accept) await router.push({ name: 'group', id });
    });
    // The invitation can be gone, also after an error.
    await load();
    await router.refocus();
  }

  $effect(() => {
    void people.version;
    untrack(() => void load());
  });
</script>

{#snippet invitations(list: GroupInvite[], isDeclined: boolean)}
  <ul class="flex flex-col gap-3">
    {#each list as invite (invite.id)}
      <li class="flex flex-col gap-3 rounded-2xl border border-control bg-surface p-4">
        <div>
          <p class="text-lg font-bold">{groupName(invite.name)}</p>
          <p>{t('group.ownedBy', { name: invite.owner.displayName })}</p>
          <p class="text-muted">{plural('count.people', invite.memberCount)}</p>
        </div>
        {#if online}
          <div class="flex flex-wrap gap-2 *:flex-auto">
            <Button kind="primary" busy={action.busy} onclick={() => respond(invite, true)}>
              {t('group.join')}
            </Button>
            {#if !isDeclined}
              <Button busy={action.busy} onclick={() => respond(invite, false)}>{t('group.decline')}</Button>
            {/if}
          </div>
          {#if !isDeclined}
            <Button
              kind="quiet"
              onclick={() => router.push({ name: 'report', kind: 'GROUP', id: invite.id })}
            >
              {t('group.report.invite')}
            </Button>
          {/if}
        {/if}
      </li>
    {/each}
  </ul>
{/snippet}

<Screen title={t('groups.title')}>
  {#snippet actions()}
    <IconButton icon="refresh" label={t('app.refresh')} busy={loading.busy} onclick={load} />
  {/snippet}
  <ErrorBox error={loading.error} retry={load} busy={loading.busy} />
  {#if groups.view}
    {const { groups: own, invites, declined } = $derived(groups.view.lists)}
    <SavedNote savedAtMs={groups.view.savedAtMs} />
    <ErrorBox error={action.error} />
    {#if invites.length}
      <Section title={t('groups.invites')}>
        <p>{t('group.join.text')}</p>
        {@render invitations(invites, false)}
      </Section>
    {/if}
    {#if own.length}
      <Section title={t('groups.yours')}>
        <LinkRows
          rows={own.map((group) => ({
            key: group.id,
            label: groupName(group.name),
            icon: 'friends',
            route: { name: 'group', id: group.id },
            note: [
              plural('count.people', group.memberCount),
              ...(group.isOwner ? [t('group.owned')] : []),
            ].join(' · '),
          }))}
        />
      </Section>
    {:else}
      <Empty text={t('groups.empty')} />
    {/if}
    {#if online}
      <Button icon="friends" onclick={() => router.push({ name: 'group-edit', id: null })}>
        {t('group.new')}
      </Button>
    {:else}
      <p class="font-semibold">{t('app.needsConnection')}</p>
    {/if}
    {#if declined.length}
      <Section title={t('groups.declined')}>
        <p>{t('groups.declined.note')}</p>
        <p>{t('group.join.text')}</p>
        {@render invitations(declined, true)}
      </Section>
    {/if}
  {:else if loading.busy}
    <Loading />
  {/if}
</Screen>
