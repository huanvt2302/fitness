<script lang="ts">
  import Icon from './Icon.svelte';
  import Image from './Image.svelte';

  /** A picture of fixed size. Without the picture, a sign of the app's own takes its place. */
  type Props = { src: string; size: number; alt: string; round?: boolean };
  let { src, size, alt, round = false }: Props = $props();
  let broken = $state(false);
</script>

<span
  class="relative flex shrink-0 items-center justify-center overflow-hidden bg-accent-soft text-accent-ink {round
    ? 'rounded-full'
    : 'rounded-control'}"
  style:width="{size}px"
  style:height="{size}px"
>
  {#if broken}<Icon name="photo" size={32} />{/if}
  <Image {src} width={size} height={size} {alt} bind:broken class="absolute inset-0 size-full object-cover">
    {#snippet fallback()}<span class="sr-only">{alt}</span>{/snippet}
  </Image>
</span>
