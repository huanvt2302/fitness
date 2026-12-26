<script lang="ts">
  import Button from '../../lib/components/Button.svelte';
  import LinkRows from '../../lib/components/LinkRows.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { Source } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import BmiCard from './BmiCard.svelte';
  import ProgramCard from './ProgramCard.svelte';

  let { done }: { done: () => Promise<void> } = $props();
  const source = new Source(async () => {
    const [programs, { bmi }] = await Promise.all([call('program_list'), call('personal_get')]);
    return { program: programs[0], bmi };
  });
</script>

<p class="text-muted">{t('personal.RESULT.why')}</p>
<Loaded {source}>
  {#snippet children({ program, bmi })}
    <BmiCard {bmi} />
    {#if program}
      <Section title={t('personal.result.plan')}><ProgramCard {program} /></Section>
    {/if}
    <LinkRows
      rows={[
        { label: t('program.all'), icon: 'list', route: { name: 'programs' } },
        { label: t('coach.new'), note: t('coach.note'), icon: 'coach', route: { name: 'coach' } },
      ]}
    />
    <Button kind="primary" onclick={() => void done()}>{t('personal.done')}</Button>
  {/snippet}
</Loaded>
