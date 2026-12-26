<script lang="ts">
  import Button from '../../lib/components/Button.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import { Source } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';

  const source = new Source(() => call('health_status'));
</script>

<Loaded {source}>
  {#snippet children(status)}
    <div class="flex flex-col gap-4 card p-5">
      {#if status.availability !== 'AVAILABLE'}
        <p>{t(`health.${status.availability}`)}</p>
      {:else if status.link === 'CONNECTED'}
        <p role="status" class="font-semibold">{t('personal.health.connected')}</p>
      {:else}
        <p>{t('health.intro')}</p>
      {/if}
      {#if status.availability !== 'UNAVAILABLE'}
        <Button icon="HEART" onclick={() => void router.push({ name: 'health' })}>
          {t(status.link === 'CONNECTED' ? 'personal.health.open' : 'personal.health.connect')}
        </Button>
      {/if}
    </div>
  {/snippet}
</Loaded>
