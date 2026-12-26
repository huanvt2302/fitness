<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { HTMLButtonAttributes } from 'svelte/elements';

  import Icon, { type IconName } from './Icon.svelte';
  import Spinner from './Spinner.svelte';

  type Props = Omit<HTMLButtonAttributes, 'class' | 'disabled'> & {
    kind?: 'primary' | 'secondary' | 'danger' | 'quiet';
    icon?: IconName;
    /** For screens that are used during sport: 56 and 80 high. */
    size?: 'normal' | 'large' | 'huge';
    /** Work is running: the button stays in place and keeps the focus, but does nothing. */
    busy?: boolean;
    children: Snippet;
  };
  let {
    kind = 'secondary',
    icon,
    size = 'normal',
    busy = false,
    type = 'button',
    onclick,
    children,
    ...rest
  }: Props = $props();

  const sizes = { normal: 'min-h-12', large: 'min-h-14 text-lg', huge: 'min-h-20 text-xl' };
  const kinds = {
    primary: 'bg-primary text-on-primary',
    secondary: 'bg-soft text-ink',
    danger: 'bg-danger text-on-danger',
    quiet: 'text-accent-ink',
  };
</script>

<button
  {type}
  class="flex {sizes[
    size
  ]} min-w-12 items-center justify-center gap-2 rounded-[1.75rem] px-5 py-2 text-center font-semibold press {kinds[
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
