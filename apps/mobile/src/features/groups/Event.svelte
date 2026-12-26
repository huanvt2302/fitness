<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { localDay, localTime, offsetAt } from '../../lib/dates';
  import { groups } from '../../lib/groups.svelte';
  import { formatDay, formatTime, t } from '../../lib/i18n';
  import { call, type GroupEvent } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { router } from '../../lib/router.svelte';
  import EventAnswers from './EventAnswers.svelte';
  import GroupScreen from './GroupScreen.svelte';
  import { hasBegun, myself } from './texts';

  let { groupId, id }: { groupId: string; id: string } = $props();
  const action = new Action();

  async function remove() {
    const text = [t('event.delete.text')];
    if (!(await router.confirm(t('event.delete.title'), text, t('event.delete')))) return;
    await action.run(async () => {
      const screen = router.screen;
      await groups.change(groupId, call('event_delete', { groupId, eventId: id }));
      await router.close(screen);
      notice.show(t('event.deleted'));
    });
  }

  /** A plan of one's own. It works in airplane mode and does not follow the event. */
  function plan({ title, startsAtMs }: GroupEvent) {
    const offset = offsetAt(startsAtMs);
    const start = { date: localDay(startsAtMs, offset), time: localTime(startsAtMs, offset) };
    void router.push({ name: 'plan-edit', id: null, ...start, title, remind: true });
  }

  const when = ({ startsAtMs }: GroupEvent) =>
    `${formatDay(localDay(startsAtMs, offsetAt(startsAtMs)), { weekday: 'long' })}, ${formatTime(startsAtMs)}`;
</script>

<GroupScreen id={groupId} title={t('event.title')}>
  {#snippet children(group, online)}
    {const event = $derived(group.events.find((item) => item.id === id))}
    {const me = $derived(myself(group))}
    <ErrorBox error={action.error} />
    {#if event}
      {const over = $derived(hasBegun(event))}
      <div class="flex flex-col gap-1">
        <h2 class="text-2xl font-bold tracking-tight">{event.title}</h2>
        <p class="font-semibold">{when(event)}</p>
        {#if event.place}<p>{t('event.place')}: {event.place}</p>{/if}
        {#if event.note}<p class="whitespace-pre-line">{event.note}</p>{/if}
        <p class="text-muted">{t('event.madeBy', { name: event.creator.displayName })}</p>
        {#if over}<p>{t('event.over')}</p>{/if}
      </div>
      {#if !over}
        <div class="flex flex-col gap-2">
          <Button icon="calendar" onclick={() => plan(event)}>{t('event.plan')}</Button>
          <p class="text-sm text-muted">{t('event.plan.note')}</p>
        </div>
      {/if}
      {#if me}<EventAnswers {groupId} {event} user={me} {online} />{/if}
      <Section title={t('event.answers')}>
        {#each ['GOING', 'MAYBE', 'NOT_GOING'] as const as answer (answer)}
          {const names = $derived(event.answers.filter((item) => item.answer === answer))}
          {#if names.length}
            <h3 class="font-semibold">{t(`event.${answer}`)} ({names.length})</h3>
            <p>{names.map(({ user }) => user.displayName).join(', ')}</p>
          {/if}
        {/each}
        {#if !event.answers.length}<p class="text-muted">{t('event.answers.none')}</p>{/if}
      </Section>
      {#if online}
        {#if event.canChange && !over}
          <Button onclick={() => router.push({ name: 'event-edit', groupId, id })}>{t('event.edit')}</Button>
        {/if}
        <div class="flex flex-wrap justify-center">
          {#if event.creator.id !== me?.id}
            <Button kind="quiet" onclick={() => router.push({ name: 'report', kind: 'EVENT', id })}>
              {t('post.report')}
            </Button>
          {/if}
          {#if event.canDelete}
            <Button kind="quiet" busy={action.busy} onclick={remove}>{t('event.delete')}</Button>
          {/if}
        </div>
      {/if}
    {:else}
      <p role="alert">{t('field.item.gone')}</p>
    {/if}
  {/snippet}
</GroupScreen>
