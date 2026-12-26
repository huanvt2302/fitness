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
    primary: 'bg-primary text-on-primary',
    secondary: 'bg-soft text-ink',
    danger: 'bg-danger text-on-danger',
    quiet: 'text-accent-ink',
  };
</script>

<button
  {type}
  class="flex min-h-12 min-w-12 items-center justify-center gap-2 rounded-[1.75rem] px-5 py-2 text-center font-semibold press {kinds[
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
