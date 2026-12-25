<script lang="ts">
  import Button from '../../lib/components/Button.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import { t } from '../../lib/i18n';

  type Props = { src: string; width: number; height: number; alt: string; offline?: boolean };
  let { src, width, height, alt, offline = false }: Props = $props();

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
    return () => clearTimeout(timer);
  });

  function onerror() {
    if (retries === PAUSES_MS.length) failed = true;
    else timer = setTimeout(() => retries++, PAUSES_MS[retries]);
  }

  function again() {
    retries = 0;
    failed = false;
  }
</script>

<!-- `width` and `height` keep the space free while the picture loads, so the text below does not jump. -->
{#if failed}
  <div class="flex flex-col items-center gap-3 bg-accent-soft px-4 py-10 text-center text-accent-ink">
    <Icon name="photo" size={32} />
    <p>{t(offline ? 'post.picture.offline' : 'post.picture.missing')}</p>
    <Button onclick={again}>{t('app.retry')}</Button>
  </div>
{:else}
  <!-- A new element each time, because a browser does not load an unchanged address again. -->
  {#key retries}
    <img
      {src}
      {width}
      {height}
      {alt}
      loading="lazy"
      decoding="async"
      class="h-auto max-h-[75dvh] w-full bg-accent-soft object-contain"
      {onerror}
    />
  {/key}
{/if}
