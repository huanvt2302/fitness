<script lang="ts">
  import { avatarPicture } from '../pictures';
  import type { UserCard } from '../ipc';

  type Props = {
    user: Pick<UserCard, 'id' | 'avatarVersion' | 'displayName'>;
    size?: number;
    /** Empty when the name is written beside the picture. */
    alt?: string;
  };
  let { user, size = 44, alt = '' }: Props = $props();

  const source = $derived(avatarPicture(user));
  let failed = $state<string | null>(null);
  const initial = $derived([...user.displayName.trim()][0]?.toLocaleUpperCase() ?? '');
</script>

<!-- The size is fixed in pixels, so that large text leaves room for the name. -->
<span
  class="flex shrink-0 items-center justify-center overflow-hidden rounded-full bg-accent-soft font-bold text-accent-ink"
  style:width="{size}px"
  style:height="{size}px"
>
  {#if source && source !== failed}
    <img
      src={source}
      width={size}
      height={size}
      {alt}
      loading="lazy"
      class="size-full object-cover"
      onerror={() => (failed = source)}
    />
  {:else}
    <svg viewBox="0 0 40 40" class="size-full" aria-hidden="true">
      <text x="20" y="27" text-anchor="middle" font-size="19" fill="currentColor">{initial}</text>
    </svg>
    {#if alt}<span class="sr-only">{alt}</span>{/if}
  {/if}
</span>
