<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Choices from '../../lib/components/Choices.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import { groups } from '../../lib/groups.svelte';
  import { t } from '../../lib/i18n';
  import { call, type EventAnswer, type GroupEvent, type UserCard } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';

  type Props = { groupId: string; event: GroupEvent; user: UserCard; online: boolean };
  let { groupId, event, user, online }: Props = $props();

  const action = new Action();
  const saved = $derived(event.answers.find((item) => item.user.id === user.id)?.answer);
  let chosen = $state<EventAnswer | undefined>(untrack(() => saved));

  /** What the server has counts, unless a newer choice is on its way. */
  $effect(() => {
    if (!action.busy) chosen = saved;
  });

  async function send(answer: EventAnswer | null) {
    await action.runLast(async () => {
      await groups.change(groupId, call('event_answer', { groupId, eventId: event.id, answer }));
    });
    if (!answer) await router.refocus();
  }
</script>

{#if online}
  <ErrorBox error={action.error} />
  <Choices
    label={t('event.answer')}
    hint={t('event.seen')}
    options={(['GOING', 'MAYBE', 'NOT_GOING'] as const).map((value) => ({
      value,
      label: t(`event.${value}`),
    }))}
    bind:value={chosen}
    onchange={(answer) => void send(answer)}
  />
  {#if saved}
    <Button busy={action.busy} onclick={() => send(null)}>{t('event.answer.takeBack')}</Button>
  {/if}
{/if}
