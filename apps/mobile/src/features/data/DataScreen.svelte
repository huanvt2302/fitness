<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import LinkRows from '../../lib/components/LinkRows.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { fitness, Source } from '../../lib/fitness.svelte';
  import { formatDay, formatNumber, formatTime, plural, t } from '../../lib/i18n';
  import { call, type DataOverview } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { router } from '../../lib/router.svelte';
  import { isEmpty } from './counts';

  const source = new Source(() => call('data_overview'));
  const action = new Action();

  function workouts({ counts, firstDate }: DataOverview): string {
    const parts = [plural('count.workouts', counts.activities), plural('count.sets', counts.sets)];
    if (firstDate) parts.push(t('data.since', { date: formatDay(firstDate, { dateStyle: 'medium' }) }));
    return parts.join(' · ');
  }

  async function erase({ counts }: DataOverview) {
    const answer = await router.ask({
      title: t('data.delete.title'),
      text: [t('data.delete.explain', { activities: counts.activities }), t('data.delete.other')],
      choices: [
        { value: 'save', label: t('data.save') },
        { value: 'delete', label: t('data.delete.confirm'), danger: true },
      ],
    });
    if (answer === 'save') await router.push({ name: 'data-export' });
    if (answer !== 'delete') return;
    await action.run(async () => {
      await call('data_delete_local');
      fitness.changed();
      notice.show(t('data.delete.done'));
    });
  }
</script>

<Screen title={t('data.title')}>
  <Loaded {source}>
    {#snippet children(overview)}
      {const counts = $derived(overview.counts)}
      <Section title={t('data.onPhone')}>
        <p>{t('activity.local')}</p>
        {#if isEmpty(counts)}<Empty text={t('data.empty')} />{/if}
        <LinkRows
          rows={[
            {
              label: t('data.workouts'),
              note: workouts(overview),
              icon: 'STRONG',
              route: { name: 'activities' },
            },
            {
              label: t('data.routes'),
              note: formatNumber(counts.routes),
              icon: 'activity',
              route: { name: 'runs' },
            },
            {
              label: t('data.health'),
              note: t('data.imported', { sessions: overview.imported, days: counts.stepDays }),
              icon: 'HEART',
              route: { name: 'health' },
            },
            {
              label: t('plan.title'),
              note: formatNumber(counts.plans),
              icon: 'calendar',
              route: { name: 'plan' },
            },
            {
              label: t('goals.title'),
              note: formatNumber(counts.goals + counts.habits),
              icon: 'target',
              route: { name: 'goals' },
            },
          ]}
        />
      </Section>
      <Section title={t('data.file')}>
        {#if overview.lastExportAtMs !== null}
          <p>{t('data.lastSaved', { date: formatTime(overview.lastExportAtMs) })}</p>
        {:else if !isEmpty(counts)}
          <p>{t('data.neverSaved')}</p>
        {/if}
        <Button kind="primary" onclick={() => router.push({ name: 'data-export' })}>{t('data.save')}</Button>
        <Button onclick={() => router.push({ name: 'data-import' })}>{t('data.restore')}</Button>
      </Section>
    {/snippet}
  </Loaded>
  <Section title={t('data.onServer')}>
    <LinkRows
      rows={[
        { label: t('data.social'), icon: 'friends', route: { name: 'delete', what: 'content' } },
        { label: t('data.google'), icon: 'profile', route: { name: 'delete', what: 'account' } },
      ]}
    />
  </Section>
  <Section title={t('data.copies')}>
    <p>{t('data.friendsCopies')}. {t('data.copies.what')}</p>
  </Section>
  {#if source.value && !isEmpty(source.value.counts)}
    {const overview = $derived(source.value)}
    <Section title={t('data.delete')}>
      <p>{t('data.delete.other')}</p>
      <ErrorBox error={action.error} />
      <Button kind="danger" busy={action.busy} onclick={() => erase(overview)}>{t('data.delete')}</Button>
    </Section>
  {/if}
</Screen>
