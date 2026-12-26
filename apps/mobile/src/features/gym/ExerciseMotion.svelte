<script lang="ts">
  import Button from '../../lib/components/Button.svelte';
  import { t } from '../../lib/i18n';
  import { figure } from '../../lib/figure.svelte';
  import { positions } from './pictures';

  /** `name`: the key of a built-in exercise. `label`: as the person reads it. */
  let { name, label }: { name: string; label: string } = $props();
  const files = $derived(positions(name, figure.sex));
  let paused = $state(false);
</script>

{#if files}
  <figure class="flex flex-col gap-2">
    <!-- Without animations both positions stand side by side. -->
    <div
      class="grid rounded-3xl bg-white p-3 shadow-card {paused ? 'grid-cols-2' : 'motion-reduce:grid-cols-2'}"
    >
      <img
        src={files.start}
        alt={t('motion.start', { name: label })}
        class="aspect-[3/4] max-h-80 w-full bg-white object-contain {paused
          ? ''
          : 'col-start-1 row-start-1 motion-reduce:col-auto motion-reduce:row-auto'}"
      />
      <img
        src={files.end}
        alt={t('motion.end', { name: label })}
        class="aspect-[3/4] max-h-80 w-full bg-white object-contain {paused
          ? ''
          : 'col-start-1 row-start-1 animate-pose motion-reduce:col-auto motion-reduce:row-auto'}"
      />
    </div>
    <div class="motion-reduce:hidden">
      <Button kind="quiet" onclick={() => (paused = !paused)}>
        {paused ? t('motion.play') : t('motion.pause')}
      </Button>
    </div>
    <figcaption class="text-sm text-muted">{t('motion.about')}</figcaption>
  </figure>
{/if}
