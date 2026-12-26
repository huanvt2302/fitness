<script lang="ts">
  import type { Action } from '../../lib/action.svelte';
  import Field from '../../lib/components/Field.svelte';
  import { t } from '../../lib/i18n';
  import { errorOf, LABELS, type Row, TARGETS } from './targets';

  let { row = $bindable(), action }: { row: Row; action: Action } = $props();
</script>

<div class="grid grid-cols-[repeat(auto-fit,minmax(8rem,1fr))] items-end gap-3">
  {#each TARGETS as target (target)}
    <Field
      label={t(LABELS[target])}
      bind:value={row[target]}
      error={errorOf(action, row, target)}
      inputmode="numeric"
    />
  {/each}
</div>
