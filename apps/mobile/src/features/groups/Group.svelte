<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import IconButton from '../../lib/components/IconButton.svelte';
  import LinkRows from '../../lib/components/LinkRows.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { groups } from '../../lib/groups.svelte';
  import { formatTime, plural, t } from '../../lib/i18n';
  import { call, type GroupDetail, type Post } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { Pager } from '../../lib/pager.svelte';
  import { people } from '../../lib/people.svelte';
  import { posts } from '../../lib/posts.svelte';
  import { router, type Choice } from '../../lib/router.svelte';
  import { followUnsent } from '../feed/follow.svelte';
  import PostList from '../feed/PostList.svelte';
  import { daysText, groupName, hasBegun, isOver, valueText } from './texts';
  import GroupScreen from './GroupScreen.svelte';

  let { id }: { id: string } = $props();

  /** What is shown before "Show all". */
  const FEW = 3;
  const action = new Action();
  let allEvents = $state(false);
  let allChallenges = $state(false);
  const title = $derived.by(() => {
    const view = groups.get(id);
    return view ? groupName(view.group.name) : t('group.title');
  });

  const pager = new Pager<Post>(
    async (cursor) => {
      const asked = posts.ask();
      const page = await call('group_posts', { groupId: id, cursor });
      page.items.forEach((post) => posts.keep(post, asked));
      return page;
    },
    (post) => post.id,
  );
  /** One's own post can have been changed to "Only me". */
  const none = $derived(pager.loaded && !pager.cursor && !posts.visible(pager.items, false).length);

  followUnsent();
  $effect(() => {
    void [posts.version, posts.published, people.version];
    untrack(() => void pager.reload());
  });

  async function openMenu(group: GroupDetail) {
    const choices: Choice[] = group.isOwner
      ? [
          { value: 'rename', label: t('group.rename') },
          { value: 'delete', label: t('group.delete'), danger: true },
        ]
      : [
          { value: 'report', label: t('group.report') },
          { value: 'leave', label: t('group.leave'), danger: true },
        ];
    const chosen = await router.ask({ title: groupName(group.name), text: [], choices });
    if (chosen === 'rename') await router.push({ name: 'group-edit', id });
    if (chosen === 'report') await router.push({ name: 'report', kind: 'GROUP', id });
    if (chosen === 'leave' || chosen === 'delete') await end(chosen, group);
  }

  async function end(what: 'leave' | 'delete', { name }: GroupDetail) {
    const question = t(`group.${what}.title`, { group: groupName(name) });
    if (!(await router.confirm(question, [t(`group.${what}.text`)], t(`group.${what}`)))) return;
    await action.run(async () => {
      const screen = router.screen;
      await call(what === 'leave' ? 'group_leave' : 'group_delete', { groupId: id });
      await router.close(screen);
      groups.remove(id);
      notice.show(t(what === 'leave' ? 'group.left' : 'group.deleted'));
    });
  }
</script>

<GroupScreen {id} {title} refresh={pager.reload}>
  {#snippet menu(group)}
    <IconButton
      icon="more"
      label={t('group.actions')}
      busy={action.busy}
      onclick={() => void openMenu(group)}
    />
  {/snippet}
  {#snippet children(group, online)}
    {const coming = $derived(group.events.filter((event) => !hasBegun(event)))}
    {const open = $derived(group.challenges.filter((challenge) => !isOver(challenge)))}
    {const events = $derived(allEvents ? group.events : coming.slice(0, FEW))}
    {const challenges = $derived(allChallenges ? group.challenges : open.slice(0, FEW))}
    <ErrorBox error={action.error} />
    {#if online}
      <Button
        kind="primary"
        icon="photo"
        onclick={() => router.push({ name: 'compose', group: { id, name: group.name } })}
      >
        {t('group.share')}
      </Button>
    {/if}
    <LinkRows
      rows={[
        {
          label: t('group.people'),
          icon: 'friends',
          route: { name: 'group-people', id },
          note: plural('count.people', group.members.length),
        },
      ]}
    />
    <Section title={t('events.title')}>
      {#if events.length}
        <LinkRows
          rows={events.map((event) => ({
            key: event.id,
            label: event.title,
            icon: 'calendar',
            route: { name: 'event', groupId: id, id: event.id },
            note: [formatTime(event.startsAtMs), ...(event.place ? [event.place] : [])].join(' · '),
          }))}
        />
      {:else}
        <p class="text-muted">{t('events.empty')}</p>
      {/if}
      {#if events.length < group.events.length}
        <Button
          kind="quiet"
          aria-label="{t('group.showAll')}: {t('events.title')}"
          onclick={() => (allEvents = true)}
        >
          {t('group.showAll')}
        </Button>
      {/if}
      {#if online}
        <Button icon="calendar" onclick={() => router.push({ name: 'event-edit', groupId: id, id: null })}>
          {t('event.new')}
        </Button>
      {/if}
    </Section>
    <Section title={t('challenges.title')}>
      {#if challenges.length}
        <LinkRows
          rows={challenges.map((challenge) => ({
            key: challenge.id,
            label: challenge.title,
            icon: 'target',
            route: { name: 'challenge', groupId: id, id: challenge.id },
            note: `${valueText(challenge.kind, challenge.target)} · ${daysText(challenge)}`,
          }))}
        />
      {:else}
        <p class="text-muted">{t('challenges.empty')}</p>
      {/if}
      {#if challenges.length < group.challenges.length}
        <Button
          kind="quiet"
          aria-label="{t('group.showAll')}: {t('challenges.title')}"
          onclick={() => (allChallenges = true)}
        >
          {t('group.showAll')}
        </Button>
      {/if}
      {#if online}
        <Button icon="target" onclick={() => router.push({ name: 'challenge-new', groupId: id })}>
          {t('challenge.new')}
        </Button>
      {/if}
    </Section>
    <Section title={t('group.posts')}>
      {#if none}<p class="text-muted">{t('group.posts.empty')}</p>{/if}
      <PostList {pager} />
    </Section>
  {/snippet}
</GroupScreen>
