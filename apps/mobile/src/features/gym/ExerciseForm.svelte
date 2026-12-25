<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Select from '../../lib/components/Select.svelte';
  import { fieldText } from '../../lib/errors';
  import { fitness } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call, type Exercise, type MuscleGroup } from '../../lib/ipc';
  import { MUSCLES } from './muscles';

  type Props = { exercise?: Exercise; name?: string; saved: (exercise: Exercise) => void };
  let { exercise, name: suggested = '', saved }: Props = $props();
  const action = new Action();
  let name = $state(untrack(() => exercise?.name ?? suggested));
  let muscleGroup = $state<MuscleGroup>(untrack(() => exercise?.muscleGroup ?? 'CHEST'));

  const save = () =>
    action.run(async () => {
      const id = exercise?.id ?? null;
      const answer = await call('exercise_save', { id, name: name.trim(), muscleGroup });
      fitness.changed();
      saved(answer);
    });
</script>

<Form {action} shown={['name']} onsubmit={save}>
  <Field label={t('gym.exercise.name')} bind:value={name} error={fieldText(action.error, 'name')} />
  <Select
    label={t('gym.exercise.group')}
    options={MUSCLES.map((value) => ({ value, label: t(`muscle.${value}`) }))}
    bind:value={muscleGroup}
  />
  <Button kind="primary" type="submit" busy={action.busy}>{t('app.save')}</Button>
</Form>
