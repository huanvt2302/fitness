<script lang="ts">
  import { onMount } from 'svelte';

  import type { Attempt } from '../lib/attempt';
  import { t } from '../lib/i18n';
  import { call, type HealthStatus, type SyncResult } from '../lib/ipc';
  import { primaryButton, secondaryButton } from '../lib/ui';

  let { attempt, changed }: { attempt: Attempt; changed: () => void } = $props();
  let health = $state<HealthStatus>();
  let result = $state<SyncResult>();

  const choose = () =>
    attempt(async () => {
      health = await call('health_request_permissions', {
        types: ['EXERCISE', 'STEPS', 'DISTANCE', 'HEART_RATE'],
      });
    });

  const sync = () =>
    attempt(async () => {
      result = await call('health_sync');
      changed();
    });

  const summary = (r: SyncResult) =>
    t('health.result')
      .replace('{added}', String(r.added))
      .replace('{updated}', String(r.updated))
      .replace('{removed}', String(r.removed));

  onMount(
    () =>
      void attempt(async () => {
        health = await call('health_status');
      }),
  );
</script>

{#if health}
  <section class="flex flex-col gap-3" aria-labelledby="health">
    <h2 id="health" class="text-xl font-semibold">{t('health.title')}</h2>
    <p>{t(`health.${health.availability}`)}</p>
    {#if health.availability === 'AVAILABLE'}
      <p>{t('health.allowed')}: {health.granted.join(', ') || t('health.none')}</p>
      <button class={secondaryButton} onclick={choose}>{t('health.connect')}</button>
      {#if health.granted.includes('EXERCISE')}
        <button class={primaryButton} onclick={sync}>{t('health.sync')}</button>
      {/if}
      {#if result}<p role="status">{summary(result)}</p>{/if}
    {/if}
  </section>
{/if}
