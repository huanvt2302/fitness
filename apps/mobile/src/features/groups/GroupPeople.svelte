<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { groups } from '../../lib/groups.svelte';
  import { t } from '../../lib/i18n';
  import { call, type UserCard } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import PeopleList from '../friends/PeopleList.svelte';
  import PersonRow from '../friends/PersonRow.svelte';
  import GroupScreen from './GroupScreen.svelte';

  let { id }: { id: string } = $props();
  const action = new Action();

  async function change(command: 'group_invite' | 'group_remove' | 'group_hand_over', user: UserCard) {
    await action.run(
      async () => void (await groups.change(id, call(command, { groupId: id, userId: user.id }))),
    );
    await router.refocus();
  }

  async function openMenu(user: UserCard) {
    const name = user.displayName;
    const chosen = await router.ask({
      title: name,
      text: [],
      choices: [
        { value: 'handOver', label: t('group.handOver') },
        { value: 'remove', label: t('group.remove'), danger: true },
      ],
    });
    if (chosen !== 'handOver' && chosen !== 'remove') return;
    const text = [t(`group.${chosen}.text`, { name })];
    if (chosen === 'handOver') text.push(t('group.handOver.invites'));
    if (!(await router.confirm(t(`group.${chosen}.title`, { name }), text, t(`group.${chosen}`)))) return;
    await change(chosen === 'remove' ? 'group_remove' : 'group_hand_over', user);
  }
</script>

<GroupScreen {id} title={t('group.people')}>
  {#snippet children(group, online)}
    {const manages = $derived(group.isOwner && online)}
    <ErrorBox error={action.error} />
    <ul class="overflow-hidden rounded-2xl border border-line bg-surface">
      {#each group.members as person (person.user.id)}
        {const { user } = $derived(person)}
        <PersonRow
          {person}
          note={user.id === group.owner.id ? t('group.owner') : undefined}
          menu={manages && user.id !== group.owner.id
            ? {
                label: t('group.person.actions', { name: user.displayName }),
                busy: action.busy,
                open: () => void openMenu(user),
              }
            : undefined}
        />
      {/each}
    </ul>
    {#if group.invited.length}
      <Section title={t('group.invited')}>
        <ul class="overflow-hidden rounded-2xl border border-line bg-surface">
          {#each group.invited as person (person.user.id)}
            {#snippet takeBack()}
              <Button busy={action.busy} onclick={() => change('group_remove', person.user)}>
                {t('group.uninvite')}
              </Button>
            {/snippet}
            <PersonRow {person} actions={manages ? takeBack : undefined} />
          {/each}
        </ul>
      </Section>
    {/if}
    {#if manages}
      <Section title={t('group.invite')}>
        <PeopleList
          filter="FRIENDS"
          without={[...group.members, ...group.invited].map(({ user }) => user.id)}
        >
          {#snippet empty()}<p class="text-muted">{t('group.invite.none')}</p>{/snippet}
          {#snippet actions({ user })}
            <Button busy={action.busy} onclick={() => change('group_invite', user)}>
              {t('group.invite.action')}
            </Button>
          {/snippet}
        </PeopleList>
      </Section>
    {/if}
  {/snippet}
</GroupScreen>
