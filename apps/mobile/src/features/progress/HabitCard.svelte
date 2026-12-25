<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import { addDays } from '../../lib/dates';
  import { fitness } from '../../lib/fitness.svelte';
  import { formatDay, t } from '../../lib/i18n';
  import { call, type Habit } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import HabitForm from './HabitForm.svelte';

  let { habit, today }: { habit: Habit; today: string } = $props();
  const id = $props.id();
  const action = new Action();
  let editing = $state(false);
  const days = $derived([6, 5, 4, 3, 2, 1, 0].map((back) => addDays(today, -back)));

  const check = (date: string, done: boolean) =>
    action.run(async () => {
      await call('habit_check', { id: habit.id, date, done });
      fitness.changed();
    });

  async function archive() {
    const label = t('habits.archive', { name: habit.name });
    if (!(await router.confirm(t('habits.archive.title'), [t('habits.archive.text')], label))) return;
    await action.run(async () => {
      await call('habit_archive', { id: habit.id });
      fitness.changed();
      await router.refocus();
    });
  }
</script>

<section aria-labelledby={id} class="flex flex-col gap-3 rounded-2xl border border-line bg-surface p-4">
  <h3 {id} class="font-bold">{habit.name}</h3>
  <p>{t('habits.week', { count: habit.weeks.at(-1)?.days ?? 0, target: habit.daysPerWeek })}</p>
  <div class="grid grid-cols-[repeat(auto-fit,minmax(3rem,1fr))] gap-1">
    {#each days as day (day)}
      {const done = $derived(habit.checkedDates.includes(day))}
      <button
        type="button"
        aria-pressed={done}
        aria-label={formatDay(day, { weekday: 'long', day: 'numeric', month: 'long' })}
        aria-disabled={action.busy || undefined}
        class="flex min-h-14 flex-col items-center justify-center rounded-xl border {done
          ? 'border-accent bg-accent text-on-accent'
          : 'border-control'}"
        onclick={() => check(day, !done)}
      >
        <span class="text-sm">{formatDay(day, { weekday: 'short' })}</span>
        <span class="flex h-5 items-center">
          {#if done}<Icon name="done" size={18} />{:else}{Number(day.slice(8))}{/if}
        </span>
      </button>
    {/each}
  </div>
  <ErrorBox error={action.error} />
  {#if editing}<HabitForm {habit} saved={() => (editing = false)} />{/if}
  <div class="flex flex-wrap gap-2">
    <Button kind="quiet" aria-expanded={editing} onclick={() => (editing = !editing)}>
      {t('habits.edit', { name: habit.name })}
    </Button>
    <Button kind="quiet" busy={action.busy} onclick={archive}>
      {t('habits.archive', { name: habit.name })}
    </Button>
  </div>
</section>
