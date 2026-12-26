<script lang="ts">
  import type { Snippet } from 'svelte';

  let { title, children }: { title: string; children: Snippet } = $props();
  const id = $props.id();
</script>

<section class="flex flex-col gap-3" aria-labelledby={id}>
  <h2 {id} class="text-lg font-semibold tracking-tight">{title}</h2>
  {@render children()}
</section>
