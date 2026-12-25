<script lang="ts">
  import { avatarPicture } from '../pictures';
  import type { UserCard } from '../ipc';
  import Image from './Image.svelte';

  type Props = {
    user: Pick<UserCard, 'id' | 'avatarVersion' | 'displayName'>;
    size?: number;
    /** Empty when the name is written beside the picture. */
    alt?: string;
  };
  let { user, size = 44, alt = '' }: Props = $props();

  const source = $derived(avatarPicture(user));
  let broken = $state(false);
  const initial = $derived([...user.displayName.trim()][0]?.toLocaleUpperCase() ?? '');
</script>

<!-- The size is fixed in pixels, so that large text leaves room for the name. -->
<span
  class="relative flex shrink-0 items-center justify-center overflow-hidden rounded-full bg-accent-soft font-bold text-accent-ink"
  style:width="{size}px"
  style:height="{size}px"
>
  {#if !source || broken}
    <svg viewBox="0 0 40 40" class="size-full" aria-hidden="true">
      <text x="20" y="27" text-anchor="middle" font-size="19" fill="currentColor">{initial}</text>
    </svg>
  {/if}
  {#snippet named()}{#if alt}<span class="sr-only">{alt}</span>{/if}{/snippet}
  {#if source}
    <Image
      src={source}
      width={size}
      height={size}
      {alt}
      bind:broken
      class="absolute inset-0 size-full object-cover"
      fallback={named}
    />
  {:else}
    {@render named()}
  {/if}
</span>
