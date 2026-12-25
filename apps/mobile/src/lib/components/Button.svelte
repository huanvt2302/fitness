<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { HTMLButtonAttributes } from 'svelte/elements';

  import Icon, { type IconName } from './Icon.svelte';
  import Spinner from './Spinner.svelte';

  type Props = Omit<HTMLButtonAttributes, 'class' | 'disabled'> & {
    kind?: 'primary' | 'secondary' | 'danger' | 'quiet';
    icon?: IconName;
    /** Work is running: the button stays in place and keeps the focus, but does nothing. */
    busy?: boolean;
    children: Snippet;
  };
  let {
    kind = 'secondary',
    icon,
    busy = false,
    type = 'button',
    onclick,
    children,
    ...rest
  }: Props = $props();

  const kinds = {
    primary: 'bg-accent text-on-accent',
    secondary: 'border border-control bg-surface text-ink',
    danger: 'bg-danger text-on-danger',
    quiet: 'text-accent-ink underline underline-offset-4',
  };
</script>

<button
  {type}
  class="flex min-h-12 min-w-12 items-center justify-center gap-2 rounded-2xl px-4 py-2 text-center font-semibold active:opacity-80 {kinds[
    kind
  ]}"
  aria-disabled={busy || undefined}
  onclick={(event) => {
    if (busy) event.preventDefault();
    else onclick?.(event);
  }}
  {...rest}
>
  {#if busy}<Spinner />{:else if icon}<Icon name={icon} size={20} />{/if}
  <span class="min-w-0">{@render children()}</span>
</button>
