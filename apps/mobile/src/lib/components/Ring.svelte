<script lang="ts">
  import type { Snippet } from 'svelte';

  /** `share`: 0 to 1. Only decoration: the same value stands beside it in words. */
  let { share, size = 88, children }: { share: number; size?: number; children?: Snippet } = $props();

  const LENGTH = 2 * Math.PI * 42;
  const filled = $derived(Math.min(Math.max(share, 0), 1) * LENGTH);
</script>

<span
  class="relative flex shrink-0 items-center justify-center text-accent-ink"
  style:width="{size}px"
  style:height="{size}px"
  aria-hidden="true"
>
  <svg viewBox="0 0 100 100" class="absolute inset-0 size-full -rotate-90" fill="none" stroke-width="11">
    <circle cx="50" cy="50" r="42" class="stroke-current opacity-15" />
    <!-- Without progress there is no line, because its round end would show as a dot. -->
    {#if filled > 0}
      <circle
        cx="50"
        cy="50"
        r="42"
        class="stroke-accent transition-[stroke-dasharray] duration-300 ease-soft"
        stroke-linecap="round"
        stroke-dasharray="{filled} {LENGTH}"
      />
    {/if}
  </svg>
  {@render children?.()}
</span>
