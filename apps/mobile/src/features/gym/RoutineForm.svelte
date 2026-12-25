<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import { fieldText } from '../../lib/errors';
  import { fitness } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call, type Exercise, type Routine } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { router } from '../../lib/router.svelte';
  import { exerciseName, readNumber } from '../../lib/values';

  /** `exercises`: those of the routine, in its order. */
  let { routine, exercises }: { routine?: Routine; exercises: Exercise[] } = $props();

  const LIMITS = { targetSets: [1, 20], targetReps: [1, 1000], restSeconds: [0, 900] } as const;
  type Target = keyof typeof LIMITS;
  const LABELS = {
    targetSets: 'gym.targetSets',
    targetReps: 'gym.targetReps',
    restSeconds: 'gym.restSeconds',
  } as const;
  const TARGETS = Object.keys(LABELS) as Target[];
  type Row = { key: number; exercise: Exercise } & Record<Target, string>;

  let lastKey = 0;
  const written = (value: number | null | undefined) => (value == null ? '' : String(value));
  const action = new Action();
  const removing = new Action();
  let name = $state(untrack(() => routine?.name ?? ''));
  let rows = $state<Row[]>(
    untrack(() =>
      exercises.map((exercise, i) => {
        const target = routine?.exercises[i];
        return {
          key: ++lastKey,
          exercise,
          targetSets: written(target?.targetSets),
          targetReps: written(target?.targetReps),
          restSeconds: written(target?.restSeconds),
        };
      }),
    ),
  );

  const add = (exercise: Exercise) =>
    void rows.push({ key: ++lastKey, exercise, targetSets: '3', targetReps: '10', restSeconds: '90' });

  function up(i: number) {
    const [row] = rows.splice(i, 1);
    if (row) rows.splice(i - 1, 0, row);
  }

  /** Rust names the wrong field, but not the row. */
  function errorOf(row: Row, target: Target): string | undefined {
    const [least, most] = LIMITS[target];
    const text = row[target].trim();
    const value = Number(text);
    const isWrong = text !== '' && !(Number.isInteger(value) && value >= least && value <= most);
    return isWrong ? fieldText(action.error, target) : undefined;
  }

  const save = () =>
    action.run(async () => {
      const screen = router.screen;
      await call('routine_save', {
        id: routine?.id ?? null,
        name: name.trim(),
        exercises: rows.map((row) => ({
          exerciseId: row.exercise.id,
          targetSets: readNumber(row.targetSets, 'targetSets'),
          targetReps: readNumber(row.targetReps, 'targetReps'),
          restSeconds: readNumber(row.restSeconds, 'restSeconds'),
        })),
      });
      await router.close(screen);
      fitness.changed();
      notice.show(t('app.saved'));
    });

  async function archive(id: string) {
    const screen = router.screen;
    const label = t('gym.routine.archive');
    const text = [t('gym.routine.archive.text')];
    if (!(await router.confirm(t('gym.routine.archive.title'), text, label))) return;
    await removing.run(async () => {
      await call('routine_archive', { id });
      await router.close(screen);
      fitness.changed();
    });
  }
</script>

<Form
  {action}
  shown={['name', 'targetSets', 'targetReps', 'restSeconds']}
  errorText={fieldText(action.error, 'exercises')}
  onsubmit={save}
>
  <Field label={t('gym.routine.name')} bind:value={name} error={fieldText(action.error, 'name')} />
  <ol class="flex flex-col gap-3">
    {#each rows as row, i (row.key)}
      {const label = $derived(exerciseName(row.exercise))}
      <li class="flex flex-col gap-3 rounded-2xl border border-line bg-surface p-4">
        <h2 class="font-bold">{i + 1}. {label}</h2>
        <div class="grid grid-cols-[repeat(auto-fit,minmax(8rem,1fr))] items-end gap-3">
          {#each TARGETS as target (target)}
            <Field
              label={t(LABELS[target])}
              bind:value={row[target]}
              error={errorOf(row, target)}
              inputmode="numeric"
            />
          {/each}
        </div>
        <div class="flex flex-wrap gap-2">
          {#if i > 0}
            <Button kind="quiet" onclick={() => up(i)}>{t('gym.exercise.up', { name: label })}</Button>
          {/if}
          <Button kind="quiet" onclick={() => rows.splice(i, 1)}>
            {t('gym.exercise.remove', { name: label })}
          </Button>
        </div>
      </li>
    {/each}
  </ol>
  {#if !rows.length}<Empty text={t('gym.empty')} />{/if}
  <Button icon="STRONG" onclick={() => void router.push({ name: 'exercises', pick: add })}>
    {t('gym.exercise.add')}
  </Button>
  <Button kind="primary" type="submit" busy={action.busy}>{t('app.save')}</Button>
</Form>
{#if routine}
  <ErrorBox error={removing.error} />
  <Button kind="quiet" busy={removing.busy} onclick={() => archive(routine.id)}>
    {t('gym.routine.archive')}
  </Button>
{/if}
