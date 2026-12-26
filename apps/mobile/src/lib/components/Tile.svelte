<script lang="ts">
  import Icon, { type IconName } from './Icon.svelte';
  import IconTile from './IconTile.svelte';
  import Spinner from './Spinner.svelte';

  type Props = {
    label: string;
    icon: IconName;
    note?: string | undefined;
    /** The one thing to do here: charcoal, and over the whole width. */
    main?: boolean;
    busy?: boolean;
    onclick: () => unknown;
  };
  let { label, icon, note, main = false, busy = false, onclick }: Props = $props();
</script>

<button
  type="button"
  class="flex min-w-0 press gap-3 rounded-card p-4 text-left {main
    ? 'col-span-full min-h-24 items-center bg-primary text-on-primary shadow-card'
    : 'min-h-28 flex-col justify-between bg-surface shadow-card'}"
  data-main={main || undefined}
  aria-disabled={busy || undefined}
  onclick={() => !busy && void onclick()}
>
  {#if main}
    <span class="flex size-12 shrink-0 items-center justify-center rounded-full bg-on-primary/15">
      {#if busy}<Spinner />{:else}<Icon name={icon} />{/if}
    </span>
  {:else if busy}<Spinner />{:else}<IconTile name={icon} />{/if}
  <span class="min-w-0 {main ? 'flex-1 text-xl' : ''} font-semibold">
    {label}
    {#if note}<span class="block text-sm font-normal {main ? '' : 'text-muted'}">{note}</span>{/if}
  </span>
  {#if main}<Icon name="next" size={20} />{/if}
</button>
