<script lang="ts" module>
  /** `value: null`: not available. `text` is the value in words. */
  export type Bar = { label: string; longLabel: string; value: number | null; text: string };
</script>

<script lang="ts">
  import { t } from '../i18n';

  type Props = { title: string; bars: Bar[]; target?: { value: number; text: string } | undefined };
  let { title, bars, target }: Props = $props();

  const HEIGHT = 120;
  const STEP = 20;
  const top = $derived(Math.max(...bars.map((bar) => bar.value ?? 0), target?.value ?? 0) || 1);
  const height = (value: number) => (value / top) * (HEIGHT - 6);
  const last = $derived(bars.at(-1));
  const highest = $derived(
    bars.reduce<Bar | undefined>(
      (best, bar) => ((bar.value ?? -1) > (best?.value ?? -1) ? bar : best),
      undefined,
    ),
  );
  const label = $derived(
    t('chart.label', {
      title,
      last: last?.longLabel ?? '',
      lastValue: last?.text ?? '',
      highest: highest?.text ?? t('activity.missing'),
    }),
  );
</script>

<figure class="flex flex-col gap-2 rounded-2xl border border-line bg-surface p-4">
  <figcaption class="font-semibold">{title}</figcaption>
  <svg
    role="img"
    aria-label={label}
    viewBox="0 0 {bars.length * STEP} {HEIGHT}"
    preserveAspectRatio="none"
    class="h-32 w-full"
  >
    {#each bars as { value }, i (i)}
      {const size = $derived(Math.max(height(value ?? 0), 1))}
      {#if value !== null}
        <rect
          x={i * STEP + 3}
          y={HEIGHT - size}
          width={STEP - 6}
          height={size}
          class={i === bars.length - 1 ? 'fill-accent' : 'fill-control'}
        />
      {/if}
    {/each}
    {#if target}
      <line
        x1="0"
        x2={bars.length * STEP}
        y1={HEIGHT - height(target.value)}
        y2={HEIGHT - height(target.value)}
        class="stroke-ink"
        stroke-width="2"
        stroke-dasharray="6 4"
        vector-effect="non-scaling-stroke"
      />
    {/if}
  </svg>
  <p class="flex justify-between text-sm text-muted" aria-hidden="true">
    <span>{bars[0]?.label}</span><span>{last?.label}: {last?.text}</span>
  </p>
  {#if target}<p class="text-sm">- - - {t('chart.target', { value: target.text })}</p>{/if}
  <details>
    <summary class="flex min-h-12 items-center font-semibold text-accent-ink underline underline-offset-4">
      {t('chart.table')}
    </summary>
    <table class="w-full text-left">
      <caption class="sr-only">{title}</caption>
      <thead>
        <tr><th scope="col">{t('chart.time')}</th><th scope="col">{t('chart.value')}</th></tr>
      </thead>
      <tbody>
        {#each bars as bar, i (i)}
          <tr class="border-t border-line">
            <th scope="row" class="py-2 pr-3 font-normal">{bar.longLabel}</th><td class="py-2">{bar.text}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </details>
</figure>
