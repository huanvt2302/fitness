<script lang="ts">
  import type { Snippet } from 'svelte';

  /** A large number with its name, for use inside `dl`. */
  let { label, children }: { label: string; children: Snippet } = $props();
</script>

<div class="flex min-w-0 flex-col justify-between gap-2 card p-4">
  <dt class="text-sm text-muted">{label}</dt>
  <dd class="text-2xl font-bold tracking-tight tabular-nums">{@render children()}</dd>
</div>
