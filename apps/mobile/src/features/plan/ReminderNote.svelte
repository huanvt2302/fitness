<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import { t } from '../../lib/i18n';
  import { call, type PhonePage, type ReminderStatus } from '../../lib/ipc';

  /** Says why a reminder may not appear, and where to change it. */
  let { status }: { status: ReminderStatus } = $props();
  const action = new Action();
  const page = $derived<PhonePage | undefined>(
    !status.allowed ? 'NOTIFICATIONS' : status.backgroundRestricted ? 'APP' : undefined,
  );
</script>

{#if page}
  <div class="flex flex-col gap-3 rounded-2xl border border-control bg-surface p-4">
    <p class="flex gap-2">
      <Icon name="bell" /><span class="min-w-0">
        {t(page === 'APP' ? 'reminders.restricted' : 'reminders.off')}
      </span>
    </p>
    <ErrorBox error={action.error} />
    <Button
      busy={action.busy}
      onclick={() => action.run(async () => void (await call('phone_page_open', { page })))}
    >
      {t('reminders.open')}
    </Button>
  </div>
{/if}
