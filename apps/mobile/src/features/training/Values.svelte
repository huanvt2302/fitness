<script lang="ts">
  import Metric from '../../lib/components/Metric.svelte';

  /** Names, each with its value in words. The value goes below the name when both do not fit. */
  let { rows }: { rows: [name: string, value: string][] } = $props();
</script>

<dl
  class="grid grid-cols-[repeat(auto-fit,minmax(min(100%,9.5rem),1fr))] gap-3 [&>:last-child:nth-child(odd)]:col-span-full"
>
  {#each rows as [name, value], i (i)}<Metric label={name}>{value}</Metric>{/each}
</dl>
