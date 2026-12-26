<script lang="ts">
  import { t } from '../../lib/i18n';

  /** `null`: not known now. */
  type Props = { label: string; value: string | null; large?: boolean };
  let { label, value, large = false }: Props = $props();
</script>

<div>
  <dt class="text-sm text-muted">{label}</dt>
  <dd class="tabular-nums {large ? 'metric' : 'text-2xl font-bold tracking-tight'}">
    {#if value === null}
      <span aria-hidden="true">–</span><span class="sr-only">{t('activity.missing')}</span>
    {:else}{value}{/if}
  </dd>
</div>
