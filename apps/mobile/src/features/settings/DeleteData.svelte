<script lang="ts">
  import { onMount, untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { groups } from '../../lib/groups.svelte';
  import { t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { posts } from '../../lib/posts.svelte';
  import { router } from '../../lib/router.svelte';
  import { session } from '../../lib/session.svelte';
  import { groupName } from '../groups/texts';

  let { what }: { what: 'content' | 'account' } = $props();

  const action = new Action();
  const reading = new Action();
  const own = $derived(groups.view?.lists.groups.filter((group) => group.isOwner) ?? []);
  const known = $derived(groups.view?.savedAtMs === null && !reading.busy && !reading.error);

  onMount(() => {
    if (untrack(() => what) === 'account') void reading.read(() => groups.loadList());
  });
  let nothing = $state(false);
  const refused = $derived(action.error?.code === 'UNAUTHENTICATED' ? t('delete.refused') : undefined);

  async function confirm() {
    const text = what === 'account' ? [t('delete.account.phone'), t('delete.final')] : [t('delete.final')];
    if (await router.confirm(t(`delete.${what}.ask`), text, t(`delete.${what}.confirm`))) await erase();
  }

  const erase = () =>
    action.run(async () => {
      nothing = false;
      const screen = router.screen;
      const done = await call(what === 'account' ? 'account_delete' : 'account_delete_content');
      // The person closed Google's sheet, so nothing was sent.
      nothing = !done;
      if (!done) return;
      if (what === 'account') await session.enter('SIGNED_OUT');
      else {
        posts.reset();
        await router.close(screen);
      }
      notice.show(t(`delete.${what}.done`));
    });
</script>

<Screen title={t(`delete.${what}`)}>
  <Section title={t('delete.gone')}><p>{t(`delete.${what}.gone`)}</p></Section>
  {#if what === 'account'}
    <p class="rounded-2xl border-2 border-danger p-4 font-semibold">{t('delete.account.phone')}</p>
    {#if !known}
      <p class="font-semibold">{t('delete.groups.unknown')}</p>
    {:else if own.length}
      <Section title={t('delete.groups')}>
        <ul class="overflow-hidden rounded-2xl border border-line bg-surface">
          {#each own as group (group.id)}
            {const name = $derived(groupName(group.name))}
            <li class="flex flex-wrap items-center gap-2 border-b border-line p-3 last:border-b-0">
              <span class="min-w-0 flex-1 font-medium">{name}</span>
              <Button
                aria-label="{t('delete.groups.handOver')}: {name}"
                onclick={() => void router.push({ name: 'group-people', id: group.id })}
              >
                {t('delete.groups.handOver')}
              </Button>
            </li>
          {/each}
        </ul>
      </Section>
    {/if}
  {/if}
  <Section title={t('delete.stays')}><p>{t(`delete.${what}.stays`)}</p></Section>
  <p class="font-semibold">{t('delete.final')}</p>
  <p>{t('delete.google')}</p>
  <ErrorBox error={action.error} text={refused} />
  <p role="status">{nothing ? t('delete.nothing') : ''}</p>
  <Button kind="danger" busy={action.busy} onclick={confirm}>{t(`delete.${what}.confirm`)}</Button>
</Screen>
