<script lang="ts">
  import LinkRows from '../../lib/components/LinkRows.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { t } from '../../lib/i18n';
  import { session } from '../../lib/session.svelte';
</script>

<Screen title={t('settings.title')}>
  <LinkRows
    rows={[
      { label: t('personal.title'), note: t('personal.note'), icon: 'target', route: { name: 'personal' } },
      { label: t('settings.appearance'), icon: 'settings', route: { name: 'appearance' } },
    ]}
  />
  <LinkRows
    rows={[
      { label: t('settings.privacy'), icon: 'lock', route: { name: 'privacy' } },
      { label: t('settings.data'), note: t('data.open'), icon: 'list', route: { name: 'data' } },
      { label: t('health.title'), icon: 'HEART', route: { name: 'health' } },
    ]}
  />
  <LinkRows
    rows={[
      {
        label: t('settings.account'),
        note: t('settings.account.note'),
        icon: 'profile',
        route: { name: 'account' },
      },
      { label: t('problems.title'), icon: 'alert', route: { name: 'problems' } },
    ]}
  />
  <p class="text-center text-sm text-muted">{t('app.version')} {session.status?.appVersion}</p>
</Screen>
