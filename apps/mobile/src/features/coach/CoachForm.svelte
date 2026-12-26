<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import LinkRows from '../../lib/components/LinkRows.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { currentLanguage, t } from '../../lib/i18n';
  import { call, type CoachDraft, type PersonalStep, type PersonalView } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { rows } from '../personal/rows';
  import Proposal from './Proposal.svelte';

  let { personal, hasPlan }: { personal: PersonalView; hasPlan: boolean } = $props();

  /** The steps whose values are sent for a plan. The age is not. */
  const SENT: PersonalStep[] = ['GOALS', 'LEVEL', 'BODY', 'MUSCLES', 'EQUIPMENT', 'SCHEDULE'];

  const action = new Action();
  let draft = $state.raw<CoachDraft>();
  const values = $derived({ ...personal.profile, age: null, sex: null });

  const ask = () =>
    action.run(async () => void (draft = await call('coach_ask_plan', { language: currentLanguage() })));

  function fill() {
    const [step, ...queue] = personal.missing;
    if (step) void router.push({ name: 'personalize', step, queue, total: personal.missing.length });
  }
</script>

{#if draft}
  <Proposal {draft} profile={personal.profile} {hasPlan} change={() => (draft = undefined)} />
{:else}
  <Section title={t('coach.values')}><LinkRows rows={rows(SENT, values)} /></Section>
  {#if personal.missing.length}
    <p>{t('coach.missing')}</p>
    <Button kind="primary" onclick={fill}>{t('coach.fill')}</Button>
  {:else}
    <p class="text-sm text-muted">{t('coach.ask.sent')}</p>
    <p class="text-sm text-muted">{t('coach.careful')}</p>
    <ErrorBox error={action.error} />
    <Button kind="primary" icon="coach" busy={action.busy} onclick={ask}>{t('coach.ask')}</Button>
    <p role="status" class="text-muted">{action.busy ? t('coach.asking') : ''}</p>
  {/if}
{/if}
