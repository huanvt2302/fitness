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
  import { formatDay, formatNumber, t } from '../../lib/i18n';
  import { call, type CoachAgreement } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import Agreement from './Agreement.svelte';
  import PlanDays from './PlanDays.svelte';

  const view = new Source(async () => {
    const [coach, exercises] = await Promise.all([call('coach_get'), call('exercise_list')]);
    return { ...coach, exercises };
  });
  const service = new Source(() => call('coach_service'));
  const action = new Action();
  const name = $derived(service.value?.service ?? null);
  const day = (date: string) => formatDay(date, { dateStyle: 'medium' });

  /** The agreement is for one service. What is saved stays readable without it. */
  const isAgreed = (agreement: CoachAgreement | null) =>
    agreement !== null && (name === null || agreement.service === name);

  async function endPlan() {
    const label = t('coach.plan.end');
    if (!(await router.confirm(t('coach.plan.end.title'), [t('coach.plan.end.text')], label))) return;
    await action.run(async () => {
      await call('coach_end_plan');
      fitness.changed();
      await router.refocus();
    });
  }

  async function withdraw() {
    const label = t('coach.withdraw');
    if (!(await router.confirm(t('coach.withdraw.title'), [t('coach.withdraw.text')], label))) return;
    await action.run(async () => {
      await call('coach_withdraw');
      fitness.changed();
      await router.refocus();
    });
  }
</script>

<Screen title={t('coach.title')}>
  <ErrorBox error={action.error} />
  <ErrorBox error={service.error} retry={service.reload} busy={service.busy} />
  {#if service.value && !service.value.service}
    <Empty text={t(service.value.isAdmin ? 'coach.off.admin' : 'coach.off')} />
  {/if}
  {#if service.value?.isAdmin}
    <LinkRows rows={[{ label: t('ai.title'), icon: 'settings', route: { name: 'ai-admin' } }]} />
  {/if}
  <Loaded source={view}>
    {#snippet children({ agreement, plan, planned, done, workouts, exercises })}
      {#if name && !isAgreed(agreement)}
        <Agreement service={name} before={agreement?.service} />
      {/if}
      {#if plan}
        <Section title={t('coach.plan')}>
          <p class="font-medium">
            {t('coach.plan.dates', {
              from: day(plan.startDate),
              to: day(plan.endDate),
              time: plan.localTime,
            })}
          </p>
          <p>{t('coach.done', { done: formatNumber(done), planned: formatNumber(planned) })}</p>
          {#if plan.summary}<p class="whitespace-pre-line">{plan.summary}</p>{/if}
          <PlanDays days={plan.days} {exercises} />
          {#if plan.progression}
            <h3 class="font-semibold">{t('coach.progression')}</h3>
            <p class="whitespace-pre-line">{plan.progression}</p>
          {/if}
        </Section>
      {/if}
      {#if name && isAgreed(agreement)}
        <Button
          kind={plan ? 'secondary' : 'primary'}
          icon="star"
          onclick={() => void router.push({ name: 'coach-new' })}
        >
          {t(plan ? 'coach.new.again' : 'coach.new')}
        </Button>
        {#if service.value}
          <p class="text-sm text-muted">
            {t('coach.used', { used: service.value.used, limit: service.value.limit })}
          </p>
        {/if}
      {/if}
      {#if workouts.length}
        <Section title={t('coach.workouts')}>
          <LinkRows
            rows={workouts.map((workout) => ({
              key: workout.sessionId,
              label: workout.title ?? t('activity.GYM'),
              note: `${day(workout.date)}, ${t(workout.isReviewed ? 'coach.reviewed' : 'coach.notReviewed')}`,
              icon: workout.isReviewed ? 'done' : 'STRONG',
              route: { name: 'activity-view', id: workout.sessionId },
            }))}
          />
        </Section>
      {/if}
      {#if plan}
        <Button busy={action.busy} onclick={endPlan}>{t('coach.plan.end')}</Button>
      {/if}
      {#if agreement && (!name || isAgreed(agreement))}
        <Section title={t('coach.agreement')}>
          <p>
            {t(agreement.afterEachWorkout ? 'coach.agreed.each' : 'coach.agreed', {
              service: agreement.service,
            })}
          </p>
          <Button kind="quiet" busy={action.busy} onclick={withdraw}>{t('coach.withdraw')}</Button>
        </Section>
      {/if}
      <p class="text-sm text-muted">{t('coach.notMedical')}</p>
    {/snippet}
  </Loaded>
</Screen>
