<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { formatNumber, t } from '../../lib/i18n';
  import { call, type AiSettings, type AiUse } from '../../lib/ipc';
  import Values from '../training/Values.svelte';
  import AiForm from './AiForm.svelte';

  const loading = new Action();
  let settings = $state.raw<AiSettings>();
  const load = () => loading.read(async () => void (settings = await call('ai_settings_get')));
  const use = ({ requests, people, inputTokens, outputTokens }: AiUse): [string, string][] => [
    [t('ai.use.requests'), formatNumber(requests)],
    [t('ai.use.people'), formatNumber(people)],
    [t('ai.use.input'), formatNumber(inputTokens)],
    [t('ai.use.output'), formatNumber(outputTokens)],
  ];

  onMount(() => void load());
</script>

<Screen title={t('ai.title')}>
  <ErrorBox error={loading.error} retry={load} busy={loading.busy} />
  {#if settings}
    <p>{t('ai.about')}</p>
    {#if settings.hasSecret}
      <AiForm {settings} saved={(now) => (settings = now)} />
    {:else}
      <p role="status" class="rounded-tile bg-danger-soft p-4 text-danger-ink">{t('ai.noSecret')}</p>
    {/if}
    <Section title={t('ai.use.today')}><Values rows={use(settings.today)} /></Section>
    <Section title={t('ai.use.month')}>
      <Values rows={use(settings.month)} />
      <p class="text-sm text-muted">{t('ai.use.note')}</p>
    </Section>
  {:else if loading.busy}
    <Loading />
  {/if}
</Screen>
