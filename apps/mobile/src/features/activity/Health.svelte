<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { t } from '../../lib/i18n';
  import { call, type HealthStatus, type SyncResult } from '../../lib/ipc';

  let { changed }: { changed: () => void } = $props();
  let health = $state.raw<HealthStatus>();
  let result = $state.raw<SyncResult>();
  const action = new Action();

  const load = () =>
    action.run(async () => {
      health = await call('health_status');
    });

  const choose = () =>
    action.run(async () => {
      health = await call('health_request_permissions', {
        types: ['EXERCISE', 'STEPS', 'DISTANCE', 'HEART_RATE'],
      });
    });

  const sync = () =>
    action.run(async () => {
      result = await call('health_sync');
      changed();
    });

  const granted = $derived(health?.granted.map((type) => t(`health.${type}`)).join(', '));

  onMount(() => void load());
</script>

<Section title={t('health.title')}>
  <ErrorBox error={action.error} retry={health ? undefined : load} busy={action.busy} />
  {#if health}
    <p>{t(`health.${health.availability}`)}</p>
    {#if health.availability === 'AVAILABLE'}
      <p>{t('health.allowed')}: {granted || t('health.none')}</p>
      <Button busy={action.busy} onclick={choose}>{t('health.connect')}</Button>
      {#if health.granted.includes('EXERCISE')}
        <Button kind="primary" busy={action.busy} onclick={sync}>{t('health.sync')}</Button>
      {/if}
      {#if result}<p role="status">{t('health.result', result)}</p>{/if}
    {/if}
  {/if}
</Section>
