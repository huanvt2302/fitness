<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import DragHandle from '../../lib/components/DragHandle.svelte';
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
  import { exerciseName } from '../../lib/values';
  import TargetFields from './TargetFields.svelte';
  import { read, reorder, type Row, rowOf, USUAL } from './targets';

  /** `exercises`: those of the routine, in its order. */
  let { routine, exercises }: { routine?: Routine; exercises: Exercise[] } = $props();

  const action = new Action();
  const removing = new Action();
  let name = $state(untrack(() => routine?.name ?? ''));
  let rows = $state<Row[]>(
    untrack(() => exercises.map((exercise, i) => rowOf(exercise, routine?.exercises[i]))),
  );

  const add = (exercise: Exercise) => void rows.push(rowOf(exercise, USUAL));

  const save = () =>
    action.run(async () => {
      const screen = router.screen;
      await call('routine_save', {
        id: routine?.id ?? null,
        name: name.trim(),
        exercises: read(rows),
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
      <li class="draggable flex flex-col gap-3 card p-4">
        <div class="-ml-3 flex items-center gap-1">
          <DragHandle
            name={label}
            index={i}
            count={rows.length}
            move={(from, to) => reorder(rows, from, to)}
          />
          <h2 class="font-bold">{i + 1}. {label}</h2>
        </div>
        <TargetFields bind:row={() => row, () => {}} {action} />
        <div class="flex flex-wrap gap-2">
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
