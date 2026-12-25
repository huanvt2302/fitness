<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { addDays, today } from '../../lib/dates';
  import { fieldText } from '../../lib/errors';
  import { fitness } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call, type PlannedWorkout } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';

  let { workout }: { workout: PlannedWorkout } = $props();
  const action = new Action();
  let date = $state(untrack(() => (workout.date < today() ? today() : addDays(workout.date, 1))));
  let time = $state(untrack(() => workout.localTime));

  const move = () =>
    action.run(async () => {
      const screen = router.screen;
      await call('occurrence_change', {
        occurrence: workout.occurrence,
        action: 'MOVE',
        newDate: date,
        newTime: time,
      });
      await router.close(screen);
      fitness.changed();
    });
</script>

<Screen title={t('plan.move.title')}>
  <p class="font-semibold">{workout.title}</p>
  <Form {action} shown={['newDate', 'newTime']} onsubmit={move}>
    <Field label={t('plan.date')} type="date" bind:value={date} error={fieldText(action.error, 'newDate')} />
    <Field label={t('plan.time')} type="time" bind:value={time} error={fieldText(action.error, 'newTime')} />
    <Button kind="primary" type="submit" busy={action.busy}>{t('plan.move')}</Button>
  </Form>
</Screen>
