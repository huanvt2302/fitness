<script lang="ts" module>
  /** `value: null`: not available. `text` is the value in words. */
  export type Bar = { label: string; longLabel: string; value: number | null; text: string };
</script>

<script lang="ts">
  import { t } from '../i18n';

  type Props = { title: string; bars: Bar[]; target?: { value: number; text: string } | undefined };
  let { title, bars, target }: Props = $props();

  const step = $derived(100 / bars.length);
  const top = $derived(Math.max(...bars.map((bar) => bar.value ?? 0), target?.value ?? 0) || 1);
  const height = (value: number) => (value / top) * 95;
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

<figure class="flex flex-col gap-3 card p-5">
  <figcaption class="font-semibold">{title}</figcaption>
  <!-- Measured in parts of the whole, so that the round ends stay round at every width. -->
  <svg role="img" aria-label={label} class="h-32 w-full">
    {#each bars as { value }, i (i)}
      {const size = $derived(Math.max(height(value ?? 0), 3))}
      {#if value !== null}
        <rect
          x="{(i + 0.18) * step}%"
          y="{100 - size}%"
          width="{0.64 * step}%"
          height="{size}%"
          rx="5"
          class={i === bars.length - 1 ? 'fill-accent' : 'fill-bar'}
        />
      {/if}
    {/each}
    {#if target}
      {const y = $derived(`${100 - height(target.value)}%`)}
      <line x1="0" x2="100%" y1={y} y2={y} class="stroke-ink" stroke-width="2" stroke-dasharray="6 4" />
    {/if}
  </svg>
  <p class="flex justify-between text-sm text-muted" aria-hidden="true">
    <span>{bars[0]?.label}</span><span>{last?.label}: {last?.text}</span>
  </p>
  {#if target}<p class="text-sm">- - - {t('chart.target', { value: target.text })}</p>{/if}
  <details>
    <summary class="flex min-h-12 items-center font-semibold text-accent-ink">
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
