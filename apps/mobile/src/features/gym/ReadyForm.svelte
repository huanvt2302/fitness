<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import DragHandle from '../../lib/components/DragHandle.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import Switch from '../../lib/components/Switch.svelte';
  import { fieldText } from '../../lib/errors';
  import { formatNumber, t } from '../../lib/i18n';
  import type {
    Exercise,
    OccurrenceRef,
    PersonalStep,
    PersonalView,
    ProgramKey,
    ReadyWorkout,
    SessionType,
  } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { settings } from '../../lib/settings.svelte';
  import { exerciseName, kilograms } from '../../lib/values';
  import { startGym } from '../activity/open';
  import { targetText } from '../coach/texts';
  import { summary } from '../personal/steps';
  import ExerciseThumb from './ExerciseThumb.svelte';
  import { countText, nameOf } from './ready';
  import TargetFields from './TargetFields.svelte';
  import { errorOf, read, reorder, type Row, rowOf, TARGETS, USUAL } from './targets';

  type Props = {
    workout: ReadyWorkout;
    personal: PersonalView;
    program: ProgramKey | null;
    occurrence: OccurrenceRef | null;
    /** Opens the choice of another workout. */
    other?: (() => Promise<void>) | undefined;
  };
  let { workout, personal, program, occurrence, other }: Props = $props();

  /** What the choice of exercises depends on. */
  const USED: PersonalStep[] = ['GOALS', 'LEVEL', 'BODY', 'EQUIPMENT'];

  const action = new Action();
  let rows = $state<Row[]>(untrack(() => workout.exercises.map((row) => rowOf(row.exercise, row))));
  let opened = $state<number>();
  const missing = $derived(USED.filter((step) => personal.missing.includes(step)));
  const isMade = $derived(workout.kind !== null);

  /** Without height, weight and sex, which are nobody's business when others see the screen. */
  const basis = $derived(
    [
      ...(['LEVEL', 'GOALS', 'EQUIPMENT'] as const)
        .filter((step) => !personal.missing.includes(step))
        .map((step) => summary(step, personal.profile)),
      ...(personal.bmi ? [`BMI ${formatNumber(personal.bmi.tenths / 10, 1)}`] : []),
    ].join(' · '),
  );

  /** A number as it was typed, or null while it is none. */
  const number = (text: string) => (/^\d+$/.test(text.trim()) ? Number(text) : null);
  const weightOf = (row: Row) =>
    workout.exercises.find(({ exercise }) => exercise.id === row.exercise.id)?.weightG ?? null;
  const isOpen = (row: Row) =>
    opened === row.key || TARGETS.some((target) => errorOf(action, row, target) !== undefined);

  function fill() {
    const [step, ...queue] = missing;
    if (step) void router.push({ name: 'personalize', step, queue, total: missing.length });
  }

  const add = () =>
    void router.push({ name: 'exercises', pick: (exercise) => void rows.push(rowOf(exercise, USUAL)) });

  /** The targets stay, because they belong to the place in the workout. */
  function swap(row: Row) {
    const pick = (exercise: Exercise) => void (row.exercise = exercise);
    void router.push({ name: 'exercises', pick, first: row.exercise.muscleGroup });
  }

  async function remove(i: number) {
    rows.splice(i, 1);
    await router.refocus();
  }

  const keeping = new Action();
  const keepOn = (keepScreenOn: boolean) => void keeping.run(() => settings.update({ keepScreenOn }));

  /** `null`: the detailed way, with a weight and repetitions for each set. */
  const start = (exercises: () => ReturnType<typeof read>, sessionType: SessionType | null) =>
    action.run(async () => {
      const screen = router.screen;
      await startGym({
        routineId: workout.routineId,
        occurrence,
        exercises: exercises(),
        title: nameOf(workout),
        sessionType,
      });
      await router.close(screen, { name: 'session' });
    });
</script>

<div class="flex flex-col gap-2 glow p-5">
  <p class="flex items-center gap-2 font-semibold">
    <Icon name="star" size={20} />{t(isMade ? 'ready.made' : 'ready.planned')}
  </p>
  {#if program && isMade}
    <p>{nameOf(workout)}. {t(`program.${program}.about`)}</p>
    {#if basis}<p class="text-sm">{basis}</p>{/if}
  {:else}
    <p class="text-sm">{t('ready.planned.about')}</p>
  {/if}
  <div class="flex flex-wrap gap-2 pt-1">
    {#if other}<Button onclick={() => void other()}>{t('ready.other')}</Button>{/if}
    {#if isMade && !missing.length}
      <Button kind="quiet" onclick={() => void router.push({ name: 'personal' })}>{t('ready.values')}</Button>
    {/if}
  </div>
</div>
{#if isMade && missing.length}
  <div class="flex flex-col gap-3 card p-4">
    <p>
      {t('ready.missing', { names: missing.map((step) => t(`personal.${step}.name`)).join(', ') })}
    </p>
    <Button onclick={fill}>{t('ready.enter')}</Button>
  </div>
{/if}

<Form
  {action}
  shown={['targetSets', 'targetReps', 'restSeconds']}
  errorText={fieldText(action.error, 'exercises')}
  onsubmit={() => start(() => read(rows), 'GUIDED_WORKOUT')}
>
  <ol class="overflow-hidden card" aria-label={t('gym.exercises')}>
    {#each rows as row, i (row.key)}
      {const name = $derived(exerciseName(row.exercise))}
      {const weight = $derived(weightOf(row))}
      <li class="draggable border-b border-line bg-surface last:border-b-0">
        <div class="flex items-center pl-1">
          <DragHandle {name} index={i} count={rows.length} move={(from, to) => reorder(rows, from, to)} />
          <button
            type="button"
            class="flex min-h-14 min-w-0 flex-1 items-center gap-3 py-3 pr-4 pl-1 text-left active:bg-accent-soft"
            aria-expanded={isOpen(row)}
            onclick={() => (opened = opened === row.key ? undefined : row.key)}
          >
            {#if !row.exercise.isCustom}<ExerciseThumb name={row.exercise.name} />{/if}
            <span class="min-w-0 flex-1">
              <span class="block font-semibold">{name}</span>
              <span class="block text-sm text-muted">
                {targetText(number(row.targetSets), number(row.targetReps), number(row.restSeconds))}
              </span>
              {#if weight !== null}
                <span class="block text-sm">{t('ready.weight', { weight: kilograms(weight) })}</span>
              {/if}
            </span>
            <span class="text-muted {isOpen(row) ? '-rotate-90' : 'rotate-90'}">
              <Icon name="next" size={18} />
            </span>
          </button>
        </div>
        {#if isOpen(row)}
          <div class="flex flex-col gap-3 px-4 pb-4">
            <TargetFields bind:row={() => row, () => {}} {action} />
            <div class="flex flex-wrap gap-2">
              <Button aria-label={t('ready.swap.label', { name })} onclick={() => swap(row)}>
                {t('ready.swap')}
              </Button>
              <Button
                kind="quiet"
                aria-label={t('gym.exercise.remove', { name })}
                onclick={() => void remove(i)}
              >
                {t('ready.remove')}
              </Button>
            </div>
          </div>
        {/if}
      </li>
    {/each}
  </ol>
  {#if !rows.length}<Empty text={t('gym.empty')} />{/if}
  <Button icon="STRONG" onclick={add}>{t('gym.exercise.add')}</Button>
  <p class="text-sm text-muted">{t('ready.firstWeight')}</p>
  <p class="text-sm text-muted">{t('program.careful')}</p>
  <ErrorBox error={keeping.error} />
  <Switch
    label={t('guided.keepOn')}
    hint={t('guided.keepOn.hint')}
    on={settings.value.keepScreenOn}
    busy={keeping.busy}
    onchange={keepOn}
  />
  <Button busy={action.busy} onclick={() => start(() => read(rows), null)}>{t('guided.detailed')}</Button>
  <Button kind="quiet" busy={action.busy} onclick={() => start(() => [], null)}>{t('ready.empty')}</Button>
  <div
    class="sticky bottom-[calc(0.75rem+env(safe-area-inset-bottom))] flex flex-wrap items-center justify-between gap-3 rounded-card bg-surface p-3 pl-5 shadow-float"
  >
    <p class="min-w-0 flex-1 basis-32 font-medium">{countText(rows.length)}</p>
    <Button kind="primary" type="submit" busy={action.busy}>{t('ready.start')}</Button>
  </div>
</Form>
