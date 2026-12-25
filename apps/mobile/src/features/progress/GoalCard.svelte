<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import BarChart from '../../lib/components/BarChart.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import { fieldText } from '../../lib/errors';
  import { fitness } from '../../lib/fitness.svelte';
  import { formatDay, t } from '../../lib/i18n';
  import { call, type Goal, type GoalKind } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { router } from '../../lib/router.svelte';
  import { amount, goalText, readTarget, writeTarget } from './goals';

  let { kind, goal }: { kind: GoalKind; goal: Goal | undefined } = $props();
  const id = $props.id();
  const action = new Action();
  let target = $state(untrack(() => (goal ? writeTarget(goal) : '')));

  const save = () =>
    action.run(async () => {
      await call('goal_save', { kind, target: readTarget(kind, target), paused: goal?.paused ?? false });
      fitness.changed();
      notice.show(t('app.saved'));
    });

  const pause = (now: Goal) =>
    action.run(async () => {
      await call('goal_save', { kind, target: now.target, paused: !now.paused });
      fitness.changed();
    });

  async function end() {
    if (!(await router.confirm(t('goals.end.title'), [t('goals.end.text')], t('goals.end')))) return;
    await action.run(async () => {
      await call('goal_end', { kind });
      target = '';
      fitness.changed();
      await router.refocus();
    });
  }
</script>

<section aria-labelledby={id} class="flex flex-col gap-4 rounded-2xl border border-line bg-surface p-4">
  <h3 {id} class="font-bold">{t(`goals.${kind}`)}</h3>
  {#if goal}
    <p class="text-xl font-bold">{goalText(goal)}</p>
    {#if goal.weeks.at(-1)?.reached}<p>{t('goals.reached')}</p>{/if}
    {#if goal.weeks.at(-1)?.withoutDistance}
      <p class="text-sm text-muted">
        {t('progress.noDistance', { count: goal.weeks.at(-1)?.withoutDistance ?? 0 })}
      </p>
    {/if}
    <BarChart
      title={t('goals.weeks')}
      bars={goal.weeks.map((week) => ({
        label: formatDay(week.weekStart, { day: 'numeric', month: 'numeric' }),
        longLabel: formatDay(week.weekStart, { day: 'numeric', month: 'long' }),
        value: week.value,
        text: week.paused ? `${amount(kind, week.value)}, ${t('goals.paused')}` : amount(kind, week.value),
      }))}
      target={{ value: goal.target, text: amount(kind, goal.target) }}
    />
  {/if}
  <Form {action} shown={['target']} onsubmit={save}>
    <Field
      label={t('goals.target')}
      bind:value={target}
      error={fieldText(action.error, 'target')}
      inputmode={kind === 'WEEKLY_RUN_DISTANCE' ? 'decimal' : 'numeric'}
    />
    <Button type="submit" busy={action.busy}>{goal ? t('app.save') : t('goals.set')}</Button>
  </Form>
  {#if goal}
    <div class="flex flex-wrap gap-2">
      <Button kind="quiet" busy={action.busy} onclick={() => pause(goal)}>
        {goal.paused ? t('goals.resume') : t('goals.pause')}
      </Button>
      <Button kind="quiet" busy={action.busy} onclick={end}>{t('goals.end')}</Button>
    </div>
  {/if}
</section>
