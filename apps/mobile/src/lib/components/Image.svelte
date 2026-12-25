<script lang="ts">
  import type { Snippet } from 'svelte';

  type Props = {
    src: string;
    width: number;
    height: number;
    alt: string;
    /** Shown in place of the picture after the last try. */
    fallback: Snippet<[again: () => void]>;
    /** The picture is missing now, but may still come. */
    broken?: boolean;
    class?: string;
  };
  let { src, width, height, alt, fallback, broken = $bindable(false), class: classes = '' }: Props = $props();

  /** Rust answers 503 while a download goes on. An image does not say why it failed, so tries are few. */
  const PAUSES_MS = [1000, 2000, 4000];
  let timer: ReturnType<typeof setTimeout> | undefined;

  /** Both start again with another address. */
  let retries = $derived.by(() => {
    void src;
    return 0;
  });
  let failed = $derived.by(() => {
    void src;
    return false;
  });

  $effect(() => {
    void src;
    broken = false;
    return () => clearTimeout(timer);
  });

  function onerror() {
    broken = true;
    if (retries === PAUSES_MS.length) failed = true;
    else timer = setTimeout(() => retries++, PAUSES_MS[retries]);
  }

  function again() {
    retries = 0;
    failed = false;
  }
</script>

{#if failed}
  {@render fallback(again)}
{:else}
  <!-- A new element each time, because a browser does not load an unchanged address again. -->
  {#key retries}
    <!-- Hidden until it has loaded after an error, because the WebView draws a sign for a broken picture. -->
    <img
      {src}
      {width}
      {height}
      {alt}
      loading="lazy"
      decoding="async"
      class="{classes} {broken ? 'opacity-0' : ''}"
      onload={() => (broken = false)}
      {onerror}
    />
  {/key}
{/if}
