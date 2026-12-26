<script lang="ts">
  import { figure } from '../../lib/figure.svelte';
  import { positions } from './pictures';

  /** The key of a built-in exercise. The name stands beside the picture. */
  let { name }: { name: string } = $props();
  const files = $derived(positions(name, figure.sex));
</script>

{#if files}
  <img src={files.end} alt="" loading="lazy" class="size-14 shrink-0 rounded-xl bg-white object-contain" />
{/if}
