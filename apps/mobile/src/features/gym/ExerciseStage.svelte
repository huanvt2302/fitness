<script lang="ts">
  import Icon from '../../lib/components/Icon.svelte';
  import { figure } from '../../lib/figure.svelte';
  import { t } from '../../lib/i18n';
  import type { Exercise } from '../../lib/ipc';
  import { exerciseName } from '../../lib/values';
  import { positions } from './pictures';

  /** The movement as large as the free space of the screen. A tap stops it, and shows both positions. */
  let { exercise }: { exercise: Exercise } = $props();
  const files = $derived(exercise.isCustom ? undefined : positions(exercise.name, figure.sex));
  const name = $derived(exerciseName(exercise));
  let paused = $state(false);
  const place = $derived(paused ? 'w-1/2' : 'w-full motion-reduce:w-1/2');
</script>

{#if files}
  <button
    type="button"
    class="relative min-h-40 w-full flex-1 overflow-hidden rounded-card bg-white shadow-card"
    aria-label={t(paused ? 'motion.play' : 'motion.pause')}
    onclick={() => (paused = !paused)}
  >
    <img
      src={files.start}
      alt={t('motion.start', { name })}
      class="absolute inset-y-0 left-0 h-full bg-white object-contain p-2 {place}"
    />
    <img
      src={files.end}
      alt={t('motion.end', { name })}
      class="absolute inset-y-0 right-0 h-full bg-white object-contain p-2 {place} {paused
        ? ''
        : 'animate-pose'}"
    />
  </button>
{:else}
  <!-- An own exercise has no pictures. -->
  <div class="flex min-h-40 flex-1 items-center justify-center rounded-card bg-accent-soft text-accent-ink">
    <Icon name="STRONG" size={96} />
  </div>
{/if}
