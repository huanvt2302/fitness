<script lang="ts">
  import { formatDay, t } from '../../lib/i18n';
  import type { PlanDay } from '../../lib/ipc';

  /** `month`: `YYYY-MM`. Days of the months beside it fill the first and last week. */
  type Props = { days: PlanDay[]; month: string; today: string; chosen: string };
  let { days, month, today, chosen = $bindable() }: Props = $props();

  const count = (day: PlanDay, isDone: boolean) =>
    day.workouts.filter(({ status }) =>
      isDone ? status === 'DONE' : status === 'PLANNED' || status === 'IN_PROGRESS',
    ).length;

  function describe(day: PlanDay): string {
    const [planned, done] = [count(day, false), count(day, true)];
    return [
      formatDay(day.date, { weekday: 'long', day: 'numeric', month: 'long' }),
      day.date === today && t('plan.today'),
      planned > 0 && t('plan.day.planned', { count: planned }),
      done > 0 && t('plan.day.done', { count: done }),
      day.restScheduleId && t('plan.rest'),
      !day.workouts.length && !day.restScheduleId && t('plan.empty'),
    ]
      .filter(Boolean)
      .join(', ');
  }
</script>

<div class="rounded-2xl border border-line bg-surface p-2">
  <div class="grid grid-cols-7 text-center text-sm text-muted" aria-hidden="true">
    {#each days.slice(0, 7) as { date } (date)}<span>{formatDay(date, { weekday: 'narrow' })}</span>{/each}
  </div>
  <div class="grid grid-cols-7">
    {#each days as day (day.date)}
      <button
        type="button"
        aria-label={describe(day)}
        aria-pressed={day.date === chosen}
        class="flex min-h-12 min-w-0 flex-col items-center justify-center gap-0.5 rounded-xl py-1 {day.date ===
        chosen
          ? 'bg-accent-soft outline-2 outline-accent'
          : ''} {day.date.startsWith(month) ? '' : 'text-muted'} {day.date === today
          ? 'font-bold underline underline-offset-4'
          : ''}"
        onclick={() => (chosen = day.date)}
      >
        <span>{Number(day.date.slice(8))}</span>
        <span class="flex h-2 items-center gap-0.5">
          {#if count(day, false)}<span class="size-2 rounded-full border-2 border-accent-ink"></span>{/if}
          {#if count(day, true)}<span class="size-2 rounded-full bg-accent-ink"></span>{/if}
          {#if day.restScheduleId}<span class="h-0.5 w-2.5 bg-ink"></span>{/if}
        </span>
      </button>
    {/each}
  </div>
</div>
