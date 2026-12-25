<script lang="ts">
  import Loaded from '../../lib/components/Loaded.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { addDays, today } from '../../lib/dates';
  import { Source } from '../../lib/fitness.svelte';
  import { formatDay, formatNumber, t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';

  /** The last 7 days, each with its number or null. */
  const source = new Source(async () => {
    const toDate = today();
    const known = await call('health_steps', { fromDate: addDays(toDate, -6), toDate });
    return Array.from({ length: 7 }, (_, back) => {
      const day = addDays(toDate, -back);
      return { day, steps: known.find((item) => item.localDate === day)?.steps ?? null };
    });
  });
</script>

<Section title={t('health.steps')}>
  <Loaded {source}>
    {#snippet children(days)}
      <dl class="grid grid-cols-[1fr_auto] gap-x-4 gap-y-2 rounded-2xl border border-line bg-surface p-4">
        {#each days as { day, steps } (day)}
          <dt>{formatDay(day, { weekday: 'long', day: 'numeric', month: 'numeric' })}</dt>
          <dd class={steps === null ? 'text-muted' : 'font-medium'}>
            {steps === null ? t('health.steps.none') : formatNumber(steps)}
          </dd>
        {/each}
      </dl>
    {/snippet}
  </Loaded>
  <p class="text-sm text-muted">{t('health.steps.note')}</p>
</Section>
