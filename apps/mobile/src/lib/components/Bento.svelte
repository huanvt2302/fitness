<script lang="ts">
  import type { Snippet } from 'svelte';

  let { children }: { children: Snippet } = $props();
</script>

<!-- Columns are measured in letters: with very large text there is one. A single last cell takes the row. -->
<div
  class="grid grid-cols-[repeat(auto-fit,minmax(min(100%,9.5rem),1fr))] gap-3 [&>:last-child:nth-child(odd):not([data-main]~*)]:col-span-full [&>[data-main]~:last-child:nth-child(even)]:col-span-full"
>
  {@render children()}
</div>
