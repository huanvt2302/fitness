<script lang="ts">
  import Icon, { type IconName } from './Icon.svelte';

  type Props = { icon: IconName; label: string; busy?: boolean; onclick: () => void };
  let { icon, label, busy = false, onclick }: Props = $props();
</script>

<button
  type="button"
  class="icon-button flex size-12 shrink-0 items-center justify-center rounded-full text-ink press active:bg-accent-soft"
  aria-label={label}
  aria-disabled={busy || undefined}
  onclick={() => !busy && onclick()}
>
  <span class={busy ? 'animate-spin' : ''}><Icon name={icon} /></span>
</button>
