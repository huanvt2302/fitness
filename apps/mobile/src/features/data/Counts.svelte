<script lang="ts">
  import { formatNumber, t } from '../../lib/i18n';
  import type { DataCounts } from '../../lib/ipc';
  import { counted } from './counts';

  let { counts }: { counts: DataCounts } = $props();
</script>

<dl
  class="wrap-normal grid grid-cols-[1fr_auto] gap-x-4 gap-y-2 rounded-2xl border border-line bg-surface p-4"
>
  {#each counted(counts) as [kind, count] (kind)}
    <dt>{t(`data.count.${kind}`)}</dt>
    <dd class="tabular-nums">{formatNumber(count)}</dd>
  {/each}
</dl>
