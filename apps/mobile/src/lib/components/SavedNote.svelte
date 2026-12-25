<script lang="ts">
  import { formatTime, t } from '../i18n';
  import Icon from './Icon.svelte';

  let { savedAtMs }: { savedAtMs: number | null } = $props();
</script>

{#if savedAtMs !== null}
  <p role="status" class="flex gap-2 rounded-2xl border border-control p-4">
    <Icon name="wait" /><span class="min-w-0">{t('app.offlineCopy', { time: formatTime(savedAtMs) })}</span>
  </p>
{/if}
