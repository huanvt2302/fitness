import { t } from '../../lib/i18n';
import { call } from '../../lib/ipc';
import { notice } from '../../lib/notice.svelte';
import { router } from '../../lib/router.svelte';

/** Explains the reminder before Android asks. The plan is saved whatever the answer is. */
export async function askForNotifications() {
  const { allowed, settings } = await call('reminder_status');
  if (allowed || !settings.enabled) return;
  const answer = await router.ask({
    title: t('reminders.ask.title'),
    text: [t('reminders.ask.text')],
    choices: [{ value: 'yes', label: t('reminders.ask.yes') }],
  });
  if (answer !== 'yes') return;
  const status = await call('reminder_ask_permission');
  if (!status.allowed) notice.show(t('reminders.off'));
}
