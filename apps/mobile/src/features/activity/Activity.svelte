<script lang="ts">
  import Screen from '../../lib/components/Screen.svelte';
  import { t } from '../../lib/i18n';
  import { session } from '../../lib/session.svelte';
  import Health from './Health.svelte';
  import Records from './Records.svelte';
  import Run from './Run.svelte';

  let records = $state<Records>();
  const changed = () => void records?.reload();
</script>

<Screen title={t('activity.title')} back={false}>
  <p class="text-muted">{t('activity.note')}</p>
  {#if session.status}
    <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 wrap-normal">
      <dt class="text-muted">{t('app.version')}</dt>
      <dd>{session.status.appVersion}</dd>
      <dt class="text-muted">{t('app.database')}</dt>
      <dd>{session.status.schemaVersion ?? t('run.unavailable')}</dd>
    </dl>
  {/if}
  <Run {changed} />
  <Health {changed} />
  <Records bind:this={records} />
</Screen>
