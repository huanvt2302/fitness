<script lang="ts">
  import Button from '../../lib/components/Button.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import { t } from '../../lib/i18n';

  type Props = { src: string; width: number; height: number; alt: string; offline?: boolean };
  let { src, width, height, alt, offline = false }: Props = $props();

  let failed = $state(false);
</script>

<!-- `width` and `height` keep the space free while the picture loads, so the text below does not jump. -->
{#if failed}
  <div class="flex flex-col items-center gap-3 bg-accent-soft px-4 py-10 text-center text-accent-ink">
    <Icon name="photo" size={32} />
    <p>{t(offline ? 'post.picture.offline' : 'post.picture.missing')}</p>
    <Button onclick={() => (failed = false)}>{t('app.retry')}</Button>
  </div>
{:else}
  <img
    {src}
    {width}
    {height}
    {alt}
    loading="lazy"
    decoding="async"
    class="h-auto max-h-[75dvh] w-full bg-accent-soft object-contain"
    onerror={() => (failed = true)}
  />
{/if}
