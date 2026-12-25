<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { groups } from '../../lib/groups.svelte';
  import { t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { router } from '../../lib/router.svelte';
  import GroupScreen from './GroupScreen.svelte';
  import NumberRow from './NumberRow.svelte';
  import { daysText, myself, valueText } from './texts';
  import YourNumber from './YourNumber.svelte';

  let { groupId, id }: { groupId: string; id: string } = $props();
  const action = new Action();

  async function remove() {
    const text = [t('challenge.delete.text')];
    if (!(await router.confirm(t('challenge.delete.title'), text, t('challenge.delete')))) return;
    await action.run(async () => {
      const screen = router.screen;
      const gone = call('challenge_delete', { groupId, challengeId: id });
      await groups.change(groupId, gone);
      await router.close(screen);
      notice.show(t('challenge.deleted'));
    });
  }
</script>

<GroupScreen id={groupId} title={t('challenge.title')}>
  {#snippet children(group, online)}
    {const challenge = $derived(group.challenges.find((item) => item.id === id))}
    {const me = $derived(myself(group))}
    <ErrorBox error={action.error} />
    {#if challenge}
      <div class="flex flex-col gap-1">
        <h2 class="text-xl font-bold">{challenge.title}</h2>
        <p>{t(`challenge.${challenge.kind}`)}</p>
        <p>{t('challenge.target')}: {valueText(challenge.kind, challenge.target)}</p>
        <p>{daysText(challenge)}</p>
        <p class="text-muted">{t('event.madeBy', { name: challenge.creator.displayName })}</p>
      </div>
      <Section title={t('challenge.people')}>
        {#if challenge.numbers.length}
          <ul class="overflow-hidden rounded-2xl border border-line bg-surface">
            {#each challenge.numbers as { user, value, sharedAtMs } (user.id)}
              <li class="border-b border-line last:border-b-0">
                <NumberRow {challenge} {user} {value} {sharedAtMs} />
              </li>
            {/each}
          </ul>
        {:else}
          <p class="text-muted">{t('challenge.none')}</p>
        {/if}
      </Section>
      {#if me}<YourNumber {group} {challenge} user={me} {online} />{/if}
      {#if online}
        <div class="flex flex-wrap justify-center">
          {#if challenge.creator.id !== me?.id}
            <Button kind="quiet" onclick={() => router.push({ name: 'report', kind: 'CHALLENGE', id })}>
              {t('post.report')}
            </Button>
          {/if}
          {#if challenge.canDelete}
            <Button kind="quiet" busy={action.busy} onclick={remove}>{t('challenge.delete')}</Button>
          {/if}
        </div>
      {/if}
    {:else}
      <p role="alert">{t('field.item.gone')}</p>
    {/if}
  {/snippet}
</GroupScreen>
