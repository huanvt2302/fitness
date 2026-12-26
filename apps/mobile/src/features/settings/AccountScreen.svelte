<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import LinkRows from '../../lib/components/LinkRows.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { session } from '../../lib/session.svelte';
  import { signOut } from '../../lib/signOut';

  const leaving = new Action();
  const reading = new Action();
  const policy = () => reading.run(async () => void (await call('phone_page_open', { page: 'POLICY' })));
</script>

<Screen title={t('settings.account')}>
  <LinkRows
    rows={[
      { label: t('terms.title'), icon: 'done', route: { name: 'terms' } },
      { label: t('delete.content'), icon: 'photo', route: { name: 'delete', what: 'content' } },
      { label: t('delete.account'), icon: 'alert', route: { name: 'delete', what: 'account' } },
    ]}
  />
  <ErrorBox error={leaving.error} />
  <Button busy={leaving.busy} onclick={() => signOut(leaving)}>{t('signOut.action')}</Button>
  {#if session.status?.hasPolicy}
    <ErrorBox error={reading.error} />
    <Button kind="quiet" busy={reading.busy} onclick={policy}>{t('settings.policy')}</Button>
  {/if}
</Screen>
