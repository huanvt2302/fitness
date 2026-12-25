<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { fitness } from '../../lib/fitness.svelte';
  import { formatDay, t } from '../../lib/i18n';
  import { call, type PlanDay } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import PlannedRow from './PlannedRow.svelte';

  let { day, today, blocked }: { day: PlanDay; today: string; blocked: boolean } = $props();
  const action = new Action();
  const name = $derived(formatDay(day.date, { weekday: 'long', day: 'numeric', month: 'long' }));

  const skipRest = (scheduleId: string) =>
    action.run(async () => {
      await call('occurrence_change', {
        occurrence: { scheduleId, originalDate: day.date },
        action: 'SKIP',
        newDate: null,
        newTime: null,
      });
      fitness.changed();
    });
</script>

<Section title={day.date === today ? `${t('plan.today')}, ${name}` : name}>
  {#if day.restScheduleId}
    {const id = $derived(day.restScheduleId)}
    <div class="flex flex-col gap-2 rounded-2xl border border-line bg-surface p-4">
      <p class="font-semibold">{t('plan.rest')}</p>
      <ErrorBox error={action.error} />
      <div class="flex flex-wrap gap-2">
        {#if day.date >= today}
          <Button busy={action.busy} onclick={() => skipRest(id)}>{t('plan.rest.skip')}</Button>
        {/if}
        <Button onclick={() => void router.push({ name: 'plan-edit', id })}>{t('plan.rest.change')}</Button>
      </div>
    </div>
  {/if}
  {#if day.workouts.length}
    <ul class="flex flex-col gap-3">
      {#each day.workouts as workout (workout.occurrence.scheduleId + workout.occurrence.originalDate)}
        <PlannedRow {workout} {today} {blocked} />
      {/each}
    </ul>
  {:else if !day.restScheduleId}
    <p class="text-muted">{t('plan.empty')}</p>
  {/if}
</Section>
