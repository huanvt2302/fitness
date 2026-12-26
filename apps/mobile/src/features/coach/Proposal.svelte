<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Select from '../../lib/components/Select.svelte';
  import { today } from '../../lib/dates';
  import { fieldText } from '../../lib/errors';
  import { fitness } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call, type CoachDraft } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { router } from '../../lib/router.svelte';
  import { wrong } from '../../lib/values';
  import { askForNotifications } from '../plan/reminders';
  import PlanDays from './PlanDays.svelte';

  type Props = { draft: CoachDraft; hasPlan: boolean; change: () => void };
  let { draft, hasPlan, change }: Props = $props();
  const action = new Action();
  let heading: HTMLElement;
  let start = $state(today());
  let time = $state('18:00');
  let weeks = $state<'4' | '8' | '12'>('4');

  /** The form with the focus has gone. */
  onMount(() => {
    window.scrollTo(0, 0);
    heading.focus({ preventScroll: true });
  });

  const save = () =>
    action.run(async () => {
      const screen = router.screen;
      if (!start) throw wrong('startDate', 'required');
      if (!time) throw wrong('localTime', 'required');
      await call('coach_save_plan', { draft, startDate: start, localTime: time, weeks: Number(weeks) });
      notice.show(t('app.saved'));
      await router.close(screen);
      fitness.changed();
      await askForNotifications();
    });
</script>

<h2 bind:this={heading} tabindex="-1" class="text-lg font-bold outline-none">{t('coach.proposal')}</h2>
{#if draft.summary}<p class="whitespace-pre-line">{draft.summary}</p>{/if}
<PlanDays days={draft.days} />
{#if draft.progression}
  <h3 class="font-semibold">{t('coach.progression')}</h3>
  <p class="whitespace-pre-line">{draft.progression}</p>
{/if}
<p class="text-sm text-muted">{t('coach.notMedical')}</p>
<Form {action} shown={['startDate', 'localTime']} onsubmit={save}>
  <Field
    label={t('plan.start.date')}
    type="date"
    bind:value={start}
    error={fieldText(action.error, 'startDate')}
  />
  <Field label={t('plan.time')} type="time" bind:value={time} error={fieldText(action.error, 'localTime')} />
  <Select
    label={t('coach.weeks')}
    options={(['4', '8', '12'] as const).map((value) => ({
      value,
      label: t('coach.weeks.value', { count: value }),
    }))}
    bind:value={weeks}
  />
  <p>{t(hasPlan ? 'coach.save.replaces' : 'coach.save.what')}</p>
  <Button kind="primary" type="submit" busy={action.busy}>{t('coach.save')}</Button>
</Form>
<Button onclick={() => !action.busy && change()}>{t('coach.change')}</Button>
