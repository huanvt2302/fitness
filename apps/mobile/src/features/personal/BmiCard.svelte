<script lang="ts">
  import Button from '../../lib/components/Button.svelte';
  import { formatNumber, t } from '../../lib/i18n';
  import type { Bmi } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';

  let { bmi }: { bmi: Bmi | null } = $props();
</script>

{#if bmi}
  <div class="flex flex-col gap-1 glow p-5">
    <p class="text-sm font-medium">{t('program.bmi')}</p>
    <p class="metric">{formatNumber(bmi.tenths / 10, 1)}</p>
    <p class="font-semibold">{t(`program.class.${bmi.class}`)}</p>
    <p class="text-sm">{t('program.bmi.about')}</p>
  </div>
{:else}
  <div class="flex flex-col gap-4 card p-5">
    <p>{t('program.bmi.none')}</p>
    <Button
      icon="profile"
      onclick={() => void router.push({ name: 'personalize', step: 'BODY', queue: [], total: 1 })}
    >
      {t('program.bmi.enter')}
    </Button>
  </div>
{/if}
