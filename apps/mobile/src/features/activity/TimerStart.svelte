<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Choices from '../../lib/components/Choices.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { fieldText } from '../../lib/errors';
  import { t } from '../../lib/i18n';
  import type { ActivityType } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { startTimer } from './open';
  import { typeOptions } from './types';

  const action = new Action();
  let type = $state<ActivityType>('RUNNING');
  let title = $state('');

  const start = () =>
    action.run(async () => {
      const screen = router.screen;
      await startTimer(type, title.trim() || null);
      await router.close(screen, { name: 'session' });
    });
</script>

<Screen title={t('activity.timer')}>
  <Form {action} shown={['title']} onsubmit={start}>
    <Choices label={t('activity.type')} options={typeOptions()} bind:value={type} />
    <Field
      label={t('activity.name')}
      hint={t('activity.optional')}
      bind:value={title}
      error={fieldText(action.error, 'title')}
    />
    <Button kind="primary" type="submit" busy={action.busy}>{t('session.start')}</Button>
  </Form>
</Screen>
