<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { today } from '../../lib/dates';
  import { Source } from '../../lib/fitness.svelte';
  import { groups } from '../../lib/groups.svelte';
  import { formatDay, plural, t } from '../../lib/i18n';
  import { call, type Challenge, type GroupDetail, type UserCard } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { router } from '../../lib/router.svelte';
  import NumberRow from './NumberRow.svelte';
  import { groupName, valueText } from './texts';

  type Props = { group: GroupDetail; challenge: Challenge; user: UserCard; online: boolean };
  let { group, challenge, user, online }: Props = $props();

  const action = new Action();
  const request = $derived({ groupId: group.id, challengeId: challenge.id });
  /** Counted on this phone. Nothing is sent. */
  const preview = new Source(() => call('challenge_preview', request));
  const shared = $derived(challenge.numbers.find((number) => number.user.id === user.id));

  async function share(value: number) {
    const done = await action.run(async () => {
      await groups.change(group.id, call('challenge_share', { ...request, value }));
      notice.show(t('challenge.sent'));
    });
    // The records or the day have changed.
    if (!done) await preview.reload();
    await router.refocus();
  }

  async function takeBack() {
    await action.run(async () => {
      await groups.change(group.id, call('challenge_take_back', request));
      notice.show(t('challenge.takenBack'));
    });
    await router.refocus();
  }
</script>

<Section title={t('challenge.yours')}>
  <ErrorBox error={action.error} />
  <Loaded source={preview}>
    {#snippet children({ value, leftOutImported, withoutDistance, isOpen })}
      {#if !isOpen}
        <p>
          {today() < challenge.startDate
            ? t('challenge.opens', { date: formatDay(challenge.startDate, { dateStyle: 'medium' }) })
            : t('challenge.over')}
        </p>
      {:else}
        {#if shared?.value === value}
          <p>{t('challenge.same')}</p>
        {:else}
          <p>
            {shared
              ? t('challenge.now', { value: valueText(challenge.kind, shared.value) })
              : t('challenge.preview')}
          </p>
          <div class="rounded-2xl border-2 border-control bg-surface">
            <NumberRow {challenge} {user} {value} sharedAtMs={Date.now()} />
          </div>
        {/if}
        {#if leftOutImported}<p>{plural('challenge.imported', leftOutImported)}</p>{/if}
        {#if withoutDistance}<p>{plural('challenge.noDistance', withoutDistance)}</p>{/if}
        <p>{t('challenge.seen', { group: groupName(group.name) })}</p>
        <p>{t('challenge.manual')}</p>
        {#if online && shared?.value !== value}
          <Button kind="primary" busy={action.busy || preview.busy} onclick={() => share(value)}>
            {t(shared ? 'challenge.shareNew' : 'challenge.share')}
          </Button>
        {/if}
      {/if}
    {/snippet}
  </Loaded>
  {#if shared && online}
    <Button busy={action.busy} onclick={takeBack}>{t('challenge.takeBack')}</Button>
  {/if}
</Section>
