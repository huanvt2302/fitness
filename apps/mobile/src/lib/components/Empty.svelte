<script lang="ts">
  import type { Snippet } from 'svelte';

  let { text, children }: { text: string; children?: Snippet } = $props();
</script>

<div class="flex flex-col gap-4 rounded-2xl border border-dashed border-control p-5 text-center text-muted">
  <p>{text}</p>
  {@render children?.()}
</div>
