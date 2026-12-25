<script lang="ts">
  import { t } from '../../lib/i18n';
  import { router } from '../../lib/router.svelte';
  import { run } from '../../lib/run.svelte';

  import RunTime from './RunTime.svelte';
  import { shortKilometres, stateText } from './texts';
</script>

{#if run.open}
  <div class="border-t border-line bg-accent-soft">
    <button
      type="button"
      class="mx-auto flex min-h-14 w-full max-w-lg flex-wrap items-center gap-x-4 px-4 py-2 text-left"
      onclick={() => void router.push({ name: 'run' })}
    >
      <span class="flex-1 font-semibold">{stateText(run.open)}</span>
      {#if run.open.state !== 'INTERRUPTED'}
        <span>
          <RunTime />{#if run.open.distanceM !== null}&nbsp;· {shortKilometres(run.open.distanceM)}{/if}
        </span>
      {/if}
      <span class="font-medium text-accent-ink">{t('plan.continue')}</span>
    </button>
  </div>
{/if}
