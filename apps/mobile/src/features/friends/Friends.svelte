<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import IconButton from '../../lib/components/IconButton.svelte';
  import LinkRows from '../../lib/components/LinkRows.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { groups } from '../../lib/groups.svelte';
  import { plural, t } from '../../lib/i18n';
  import { people } from '../../lib/people.svelte';
  import { router } from '../../lib/router.svelte';
  import PeopleList from './PeopleList.svelte';
  import { respond } from './relations';

  const action = new Action();
  const invitations = $derived(groups.view?.lists.invites.length ?? 0);

  /** Only for the number of invitations. The groups have their own screen, which shows what went wrong. */
  onMount(() => void groups.loadList().catch(() => undefined));
</script>

<Screen title={t('friends.title')} back={false}>
  {#snippet actions()}
    <IconButton icon="refresh" label={t('app.refresh')} onclick={people.changed} />
  {/snippet}
  <div class="flex flex-wrap gap-3 *:flex-1 *:basis-36">
    <Button kind="primary" icon="search" onclick={() => router.push({ name: 'search' })}>
      {t('friends.find')}
    </Button>
    <Button icon="code" onclick={() => router.push({ name: 'invite' })}>{t('friends.code')}</Button>
  </div>
  <LinkRows
    rows={[
      {
        label: t('groups.title'),
        icon: 'friends',
        route: { name: 'groups' },
        ...(invitations ? { note: plural('groups.waiting', invitations) } : {}),
      },
    ]}
  />
  <Section title={t('friends.received')}>
    <ErrorBox error={action.error} />
    <PeopleList filter="RECEIVED">
      {#snippet empty()}<p class="text-muted">{t('friends.received.empty')}</p>{/snippet}
      {#snippet actions({ user })}
        <Button kind="primary" busy={action.busy} onclick={() => respond(action, user, true)}>
          {t('person.accept')}
        </Button>
        <Button busy={action.busy} onclick={() => respond(action, user, false)}>{t('person.decline')}</Button>
      {/snippet}
    </PeopleList>
  </Section>
  <Section title={t('friends.yours')}>
    <PeopleList filter="FRIENDS">
      {#snippet empty()}<Empty text={t('friends.empty')} />{/snippet}
    </PeopleList>
  </Section>
  <LinkRows
    rows={[
      { label: t('friends.close'), icon: 'star', route: { name: 'people', filter: 'CLOSE_FRIENDS' } },
      { label: t('friends.sent'), icon: 'wait', route: { name: 'people', filter: 'SENT' } },
    ]}
  />
</Screen>
