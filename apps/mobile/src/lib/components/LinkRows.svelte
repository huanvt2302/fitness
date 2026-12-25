<script lang="ts">
  import { router, type Route } from '../router.svelte';
  import Icon, { type IconName } from './Icon.svelte';

  type Row = { label: string; icon: IconName; route: Route; note?: string };
  let { rows }: { rows: Row[] } = $props();
</script>

<ul class="overflow-hidden rounded-2xl border border-line bg-surface">
  {#each rows as row (row.label)}
    <li class="border-b border-line last:border-b-0">
      <button
        type="button"
        class="flex min-h-14 w-full items-center gap-3 px-4 py-3 text-left font-medium active:bg-accent-soft"
        onclick={() => void router.push(row.route)}
      >
        <span class="text-accent-ink"><Icon name={row.icon} /></span>
        <span class="flex min-w-0 flex-1 flex-col">
          <span>{row.label}</span>
          {#if row.note}<span class="text-sm font-normal text-muted">{row.note}</span>{/if}
        </span>
        <span class="text-muted"><Icon name="next" size={18} /></span>
      </button>
    </li>
  {/each}
</ul>
