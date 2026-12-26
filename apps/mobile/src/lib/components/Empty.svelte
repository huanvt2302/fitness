<script lang="ts">
  import type { Snippet } from 'svelte';

  let { text, children }: { text: string; children?: Snippet } = $props();
</script>

<div class="flex flex-col gap-4 rounded-card border border-dashed border-control p-6 text-center text-muted">
  <p>{text}</p>
  {@render children?.()}
</div>
