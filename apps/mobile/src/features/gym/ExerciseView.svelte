<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import BarChart, { type Bar } from '../../lib/components/BarChart.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { fitness, Source } from '../../lib/fitness.svelte';
  import { formatDay, plural, t } from '../../lib/i18n';
  import { call, type ExerciseHistory, type RecordSet } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { router } from '../../lib/router.svelte';
  import { exerciseName, kilograms, setText } from '../../lib/values';
  import ExerciseForm from './ExerciseForm.svelte';
  import ExerciseMotion from './ExerciseMotion.svelte';

  let { id }: { id: string } = $props();
  const source = new Source(() => call('exercise_history', { id }));
  const action = new Action();

  /** Without any weight, as with push-ups, the repetitions tell more. */
  const isWeighted = ({ points }: ExerciseHistory) => points.some((point) => point.topWeightG !== null);
  const bars = (history: ExerciseHistory): Bar[] =>
    history.points.map(({ date, topReps, topWeightG }) => ({
      label: formatDay(date, { day: 'numeric', month: 'numeric' }),
      longLabel: formatDay(date, { dateStyle: 'long' }),
      ...(isWeighted(history)
        ? {
            value: topWeightG && topWeightG / 1000,
            text: topWeightG === null ? t('activity.missing') : kilograms(topWeightG),
          }
        : { value: topReps, text: plural('gym.set.reps', topReps) }),
    }));
  const recordText = (set: RecordSet) => `${setText(set)}, ${formatDay(set.date, { dateStyle: 'medium' })}`;

  async function archive() {
    const screen = router.screen;
    const label = t('gym.exercise.archive');
    const text = [t('gym.exercise.archive.text')];
    if (!(await router.confirm(t('gym.exercise.archive.title'), text, label))) return;
    await action.run(async () => {
      await call('exercise_archive', { id });
      await router.close(screen);
      fitness.changed();
    });
  }
</script>

<Screen title={source.value ? exerciseName(source.value.exercise) : t('gym.exercises')}>
  <Loaded {source}>
    {#snippet children(history)}
      <p class="text-muted">{t(`muscle.${history.exercise.muscleGroup}`)}</p>
      {#if !history.exercise.isCustom}
        <ExerciseMotion name={history.exercise.name} label={exerciseName(history.exercise)} />
      {/if}
      {#if history.points.length}
        <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 card p-4">
          {#if history.heaviest}
            <dt class="text-muted">{t('gym.heaviest')}</dt>
            <dd>{recordText(history.heaviest)}</dd>
          {/if}
          {#if history.mostReps}
            <dt class="text-muted">{t('gym.mostReps')}</dt>
            <dd>{recordText(history.mostReps)}</dd>
          {/if}
        </dl>
        <Section title={t('gym.history')}>
          <BarChart
            title={isWeighted(history) ? t('gym.history.weight') : t('gym.history.reps')}
            bars={bars(history)}
          />
        </Section>
      {:else}
        <Empty text={t('gym.history.empty')} />
      {/if}
      {#if history.exercise.isCustom}
        <Section title={t('gym.exercise.edit')}>
          <ExerciseForm exercise={history.exercise} saved={() => notice.show(t('app.saved'))} />
          <ErrorBox error={action.error} />
          <Button kind="quiet" busy={action.busy} onclick={archive}>{t('gym.exercise.archive')}</Button>
        </Section>
      {/if}
    {/snippet}
  </Loaded>
</Screen>
