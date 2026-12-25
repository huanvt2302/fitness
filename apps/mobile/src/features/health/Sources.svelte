<script lang="ts">
  import Section from '../../lib/components/Section.svelte';
  import { plural, t } from '../../lib/i18n';
  import type { HealthSourceApp } from '../../lib/ipc';
  import { deviceText } from './device';

  let { sources }: { sources: HealthSourceApp[] } = $props();
</script>

<Section title={t('health.sources')}>
  {#if sources.length}
    <ul class="overflow-hidden rounded-2xl border border-line bg-surface">
      {#each sources as source, index (index)}
        <li class="border-b border-line px-4 py-3 last:border-b-0">
          <span class="block font-medium">{source.name}</span>
          <span class="block text-sm text-muted">
            {[deviceText(source), plural('count.workouts', source.sessions)].filter(Boolean).join(' · ')}
          </span>
        </li>
      {/each}
    </ul>
  {:else}
    <p>{t('health.sources.none')}</p>
  {/if}
</Section>
