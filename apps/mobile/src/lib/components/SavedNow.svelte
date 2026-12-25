<script lang="ts">
  import { t } from '../i18n';

  /** What the server has now, beside what the person typed. */
  let { lines }: { lines: string[] } = $props();
</script>

{#if lines.length}
  <div role="status" class="flex flex-col gap-1 rounded-2xl border border-control p-4">
    <p class="font-semibold">{t('edit.savedNow')}</p>
    {#each lines as line (line)}<p class="whitespace-pre-line">{line}</p>{/each}
  </div>
{/if}
