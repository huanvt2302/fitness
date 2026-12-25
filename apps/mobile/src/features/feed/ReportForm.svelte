<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Choices from '../../lib/components/Choices.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { fieldText } from '../../lib/errors';
  import { t } from '../../lib/i18n';
  import { call, type ReportReason, type ReportTarget } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { router } from '../../lib/router.svelte';

  let { kind, id }: { kind: ReportTarget; id: string } = $props();

  const reasons: ReportReason[] = [
    'HARASSMENT',
    'SEXUAL',
    'VIOLENCE',
    'SELF_HARM',
    'SPAM',
    'PRIVACY',
    'OTHER',
  ];
  const action = new Action();
  let reason = $state<ReportReason>();
  let details = $state('');
  let asked = $state(false);

  async function send() {
    asked = true;
    // Without a choice there is no request to send.
    if (!reason) return;
    const report = { targetKind: kind, targetId: id, reason, details };
    await action.run(async () => {
      const screen = router.screen;
      await call('report_create', report);
      await router.close(screen);
      notice.show(t('report.sent'));
    });
  }
</script>

<Screen title={t('report.title')}>
  <p>{t(`report.${kind}`)} {t('report.note')}</p>
  <Form {action} shown={['details']} onsubmit={send}>
    <Choices
      label={t('report.reason')}
      options={reasons.map((value) => ({ value, label: t(`report.${value}`) }))}
      bind:value={reason}
      error={asked && !reason ? t('report.reason.required') : undefined}
    />
    <Field
      label={t('report.details')}
      bind:value={details}
      error={fieldText(action.error, 'details')}
      multiline
    />
    <Button kind="primary" type="submit" busy={action.busy}>{t('report.send')}</Button>
  </Form>
</Screen>
