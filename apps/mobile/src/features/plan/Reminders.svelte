<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Checkbox from '../../lib/components/Checkbox.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import Switch from '../../lib/components/Switch.svelte';
  import { fieldText } from '../../lib/errors';
  import { Source } from '../../lib/fitness.svelte';
  import { formatTime, t } from '../../lib/i18n';
  import { call, type ReminderSettings } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import ReminderNote from './ReminderNote.svelte';

  const source = new Source(() => call('reminder_status'));
  const switching = new Action();
  const saving = new Action();
  let quiet = $state({ use: false, from: '22:00', until: '07:00' });
  let isFilled = false;
  $effect(() => {
    // Only once: what is typed stays when the screen reads again.
    if (!source.value || isFilled) return;
    isFilled = true;
    const { quietFrom, quietUntil } = source.value.settings;
    if (quietFrom && quietUntil) quiet = { use: true, from: quietFrom, until: quietUntil };
  });

  const update = async (settings: ReminderSettings) => {
    source.value = await call('reminder_update', settings);
  };
  const toggle = (settings: ReminderSettings, enabled: boolean) =>
    switching.run(async () => {
      await update({ ...settings, enabled });
      if (enabled && !source.value?.allowed) source.value = await call('reminder_ask_permission');
    });
  const save = (settings: ReminderSettings) =>
    saving.run(async () => {
      const [quietFrom, quietUntil] = quiet.use ? [quiet.from, quiet.until] : [null, null];
      await update({ ...settings, quietFrom, quietUntil });
      notice.show(t('app.saved'));
    });
</script>

<Screen title={t('reminders.title')}>
  <Loaded {source}>
    {#snippet children(status)}
      <ErrorBox error={switching.error} />
      <Switch
        label={t('reminders.on')}
        hint={t('reminders.on.hint')}
        on={status.settings.enabled}
        busy={switching.busy}
        onchange={(on) => toggle(status.settings, on)}
      />
      {#if status.settings.enabled}
        <ReminderNote {status} />
        <p>
          {status.nextAtMs === null
            ? t('reminders.next.none')
            : t('reminders.next', { time: formatTime(status.nextAtMs) })}
        </p>
      {/if}
      <Section title={t('reminders.quiet')}>
        <Form action={saving} shown={['quietHours']} onsubmit={() => save(status.settings)}>
          <Checkbox
            label={t('reminders.quiet.use')}
            bind:checked={quiet.use}
            error={fieldText(saving.error, 'quietHours')}
          />
          {#if quiet.use}
            <Field label={t('reminders.quiet.from')} type="time" bind:value={quiet.from} />
            <Field label={t('reminders.quiet.until')} type="time" bind:value={quiet.until} />
            <p class="text-sm text-muted">{t('reminders.quiet.note')}</p>
          {/if}
          <Button kind="primary" type="submit" busy={saving.busy}>{t('app.save')}</Button>
        </Form>
      </Section>
      <p class="text-sm text-muted">{t('reminders.late')}</p>
      <p class="text-sm text-muted">{t('reminders.battery')}</p>
    {/snippet}
  </Loaded>
</Screen>
