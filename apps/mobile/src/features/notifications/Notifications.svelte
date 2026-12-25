<script lang="ts">
  import { untrack } from 'svelte';

  import Avatar from '../../lib/components/Avatar.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import IconButton from '../../lib/components/IconButton.svelte';
  import PagerEnd from '../../lib/components/PagerEnd.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { formatTime, t } from '../../lib/i18n';
  import { call, type SocialNotification } from '../../lib/ipc';
  import { notifications } from '../../lib/notifications.svelte';
  import { Pager } from '../../lib/pager.svelte';
  import { people } from '../../lib/people.svelte';
  import { router, type Route } from '../../lib/router.svelte';
  import { groupName } from '../groups/texts';

  const pager = new Pager<SocialNotification>(
    async (cursor) => {
      const page = await call('notification_list', { cursor });
      const newest = page.items[0];
      // Losing this only shows the same ones as new again.
      if (!cursor && newest) void notifications.seen(newest.createdAtMs).catch(() => undefined);
      return page;
    },
    ({ id }) => id,
  );

  const text = ({ kind, actor, group, title }: SocialNotification) =>
    t(`notification.${kind}`, {
      name: actor.displayName,
      group: groupName(group?.name),
      title: title ?? '',
    });

  function target({ kind, actor, targetId, group }: SocialNotification): Route {
    const groupId = group?.id ?? '';
    switch (kind) {
      case 'FRIEND_REQUEST':
        return { name: 'friends' };
      case 'FRIEND_ACCEPTED':
        return { name: 'person', id: actor.id };
      case 'POST_COMMENT':
      case 'POST_REACTION':
        return { name: 'post', id: targetId };
      case 'GROUP_INVITE':
        return { name: 'groups' };
      case 'CHALLENGE_NEW':
        return { name: 'challenge', groupId, id: targetId };
      case 'EVENT_NEW':
      case 'EVENT_CHANGED':
        return { name: 'event', groupId, id: targetId };
      default:
        return { name: 'group', id: groupId };
    }
  }

  const open = (item: SocialNotification) => {
    const route = target(item);
    void (route.name === 'friends' ? router.tab('friends') : router.push(route));
  };

  $effect(() => {
    void people.version;
    untrack(() => void pager.reload());
  });
</script>

<Screen title={t('notifications.title')}>
  {#snippet actions()}
    <IconButton icon="refresh" label={t('app.refresh')} busy={pager.busy} onclick={pager.reload} />
  {/snippet}
  <p class="text-muted">{t('notifications.none')}</p>
  {#if pager.items.length}
    <ul class="overflow-hidden rounded-2xl border border-line bg-surface" aria-busy={pager.busy}>
      {#each pager.items as item (item.id)}
        <li class="border-b border-line last:border-b-0">
          <button
            type="button"
            class="flex min-h-14 w-full items-center gap-3 px-4 py-3 text-left active:bg-accent-soft"
            onclick={() => open(item)}
          >
            <Avatar user={item.actor} />
            <span class="min-w-0 flex-1">
              <span class="block {item.isNew ? 'font-bold' : ''}">{text(item)}</span>
              <span class="block text-sm text-muted">{formatTime(item.createdAtMs)}</span>
              {#if item.isNew}
                <span class="flex items-center gap-1.5 text-sm font-bold text-accent-ink">
                  <span class="size-2 rounded-full bg-accent" aria-hidden="true"></span>
                  {t('notifications.new')}
                </span>
              {/if}
            </span>
          </button>
        </li>
      {/each}
    </ul>
  {:else if pager.loaded && !pager.cursor}
    <Empty text={t('notifications.empty')} />
  {/if}
  <PagerEnd {pager} />
</Screen>
