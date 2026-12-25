<script lang="ts">
  import { t } from '../../lib/i18n';
  import type { RouteShape } from '../../lib/ipc';

  let { shape }: { shape: RouteShape } = $props();
</script>

<svg
  viewBox="0 0 1000 1000"
  role="img"
  aria-label={t('run.route.name')}
  class="w-full rounded-2xl border border-line bg-surface text-accent-ink"
>
  {#each shape.lines as line, index (index)}
    <polyline
      points={line.map((point) => point.join(',')).join(' ')}
      fill="none"
      stroke="currentColor"
      stroke-width="10"
      stroke-linejoin="round"
      stroke-linecap="round"
    />
  {/each}
  <!-- A ring at the start and a full dot at the end, so that they differ without color. -->
  {#if shape.start}
    <circle
      cx={shape.start[0]}
      cy={shape.start[1]}
      r="16"
      class="fill-surface"
      stroke="currentColor"
      stroke-width="8"
    />
  {/if}
  {#if shape.end}<circle cx={shape.end[0]} cy={shape.end[1]} r="18" fill="currentColor" />{/if}
</svg>
