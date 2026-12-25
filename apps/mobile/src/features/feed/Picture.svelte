<script lang="ts">
  import Button from '../../lib/components/Button.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import Image from '../../lib/components/Image.svelte';
  import { t } from '../../lib/i18n';

  type Props = { src: string; width: number; height: number; alt: string; offline?: boolean };
  let { src, width, height, alt, offline = false }: Props = $props();
</script>

<!-- `width` and `height` keep the space free while the picture loads, so the text below does not jump. -->
<div class="bg-accent-soft text-accent-ink">
  <Image {src} {width} {height} {alt} class="h-auto max-h-[75dvh] w-full object-contain">
    {#snippet fallback(again)}
      <div class="flex flex-col items-center gap-3 px-4 py-10 text-center">
        <Icon name="photo" size={32} />
        <p>{t(offline ? 'post.picture.offline' : 'post.picture.missing')}</p>
        <Button onclick={again}>{t('app.retry')}</Button>
      </div>
    {/snippet}
  </Image>
</div>
