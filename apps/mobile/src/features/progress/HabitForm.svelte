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
  import { call, type Habit } from '../../lib/ipc';

  let { habit, saved }: { habit?: Habit; saved: () => void } = $props();
  const action = new Action();
  let name = $state(untrack(() => habit?.name ?? ''));
  let days = $state(untrack(() => String(habit?.daysPerWeek ?? 7)));

  const save = () =>
    action.run(async () => {
      await call('habit_save', { id: habit?.id ?? null, name: name.trim(), daysPerWeek: Number(days) });
      fitness.changed();
      saved();
    });
</script>

<Form {action} shown={['name']} onsubmit={save}>
  <Field label={t('habits.name')} bind:value={name} error={fieldText(action.error, 'name')} />
  <Select
    label={t('habits.days')}
    options={['1', '2', '3', '4', '5', '6', '7'].map((value) => ({ value, label: value }))}
    bind:value={days}
  />
  <Button kind="primary" type="submit" busy={action.busy}>{t('app.save')}</Button>
</Form>
