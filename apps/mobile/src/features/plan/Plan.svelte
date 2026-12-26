<script lang="ts">
  import Button from '../../lib/components/Button.svelte';
  import IconButton from '../../lib/components/IconButton.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Tabs from '../../lib/components/Tabs.svelte';
  import { addDays, addMonths, firstOfMonth, monday, today } from '../../lib/dates';
  import { Source } from '../../lib/fitness.svelte';
  import { formatDay, t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { openSession } from '../activity/open';
  import MonthGrid from './MonthGrid.svelte';
  import PlanDay from './PlanDay.svelte';
  import ReminderNote from './ReminderNote.svelte';

  let view = $state<'week' | 'month'>('week');
  /** The day that was chosen. Its week or month is shown. */
  let day = $state(today());
  const from = $derived(view === 'week' ? monday(day) : monday(firstOfMonth(day)));
  const to = $derived(
    view === 'week' ? addDays(from, 6) : addDays(monday(addDays(addMonths(day, 1), -1)), 6),
  );

  const plan = new Source(() => call('plan_get', { fromDate: from, toDate: to }));
  const open = new Source(openSession);
  const reminders = new Source(() => call('reminder_status'));

  const step = (count: number) =>
    void (day = view === 'week' ? addDays(day, count * 7) : addMonths(day, count));
  const range = $derived(
    view === 'week'
      ? `${formatDay(from, { day: 'numeric', month: 'short' })} – ${formatDay(to, { dateStyle: 'medium' })}`
      : formatDay(day, { month: 'long', year: 'numeric' }),
  );
  /** A new plan cannot begin before today. */
  const start = $derived(day < today() ? today() : day);
</script>

<Screen title={t('plan.title')}>
  <Tabs
    label={t('plan.view')}
    options={[
      { value: 'week', label: t('plan.week') },
      { value: 'month', label: t('plan.month') },
    ]}
    bind:value={view}
  />
  <div class="flex items-center gap-1">
    <IconButton icon="back" label={t('plan.previous')} onclick={() => step(-1)} />
    <p role="status" class="min-w-0 flex-1 text-center font-semibold">{range}</p>
    <IconButton icon="next" label={t('plan.next')} onclick={() => step(1)} />
    <Button kind="quiet" onclick={() => (day = today())}>{t('plan.today')}</Button>
  </div>
  {#if reminders.value?.nextAtMs}<ReminderNote status={reminders.value} />{/if}
  <Loaded source={plan}>
    {#snippet children(shown)}
      {#if view === 'month'}
        <MonthGrid days={shown.days} month={day.slice(0, 7)} today={shown.today} bind:chosen={day} />
        {#each shown.days.filter((item) => item.date === day) as item (item.date)}
          <PlanDay day={item} today={shown.today} blocked={Boolean(open.value)} />
        {/each}
      {:else}
        {#each shown.days as item (item.date)}
          <PlanDay day={item} today={shown.today} blocked={Boolean(open.value)} />
        {/each}
      {/if}
    {/snippet}
  </Loaded>
  <Button
    kind="primary"
    icon="calendar"
    onclick={() => void router.push({ name: 'plan-edit', id: null, date: start })}
  >
    {t('plan.add')}
  </Button>
  <Button icon="list" onclick={() => void router.push({ name: 'programs' })}>{t('program.title')}</Button>
  <Button onclick={() => void router.push({ name: 'plan-edit', id: null, date: start, rest: true })}>
    {t('plan.addRest')}
  </Button>
</Screen>
