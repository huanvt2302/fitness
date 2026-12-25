<script lang="ts">
  /** Names, each with its value in words. The value goes below the name when both do not fit. */
  let { rows }: { rows: [name: string, value: string][] } = $props();
</script>

<dl class="flex flex-col gap-2 rounded-2xl border border-line bg-surface p-4">
  {#each rows as [name, value], i (i)}
    <div class="flex flex-wrap justify-between gap-x-4">
      <dt>{name}</dt>
      <dd class="font-medium tabular-nums">{value}</dd>
    </div>
  {/each}
</dl>
