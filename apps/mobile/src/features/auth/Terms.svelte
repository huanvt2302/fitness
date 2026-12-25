<script lang="ts">
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { t } from '../../lib/i18n';

  const parts = [1, 2, 3, 4, 5, 6] as const;
</script>

<Screen title={t('terms.title')}>
  <p class="rounded-2xl border border-control p-4 font-semibold">{t('terms.draft')}</p>
  {#each parts as part (part)}
    <Section title={t(`terms.${part}.title`)}><p>{t(`terms.${part}.text`)}</p></Section>
  {/each}
</Screen>
