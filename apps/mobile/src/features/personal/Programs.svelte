<script lang="ts">
  import LinkRows from '../../lib/components/LinkRows.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { Source } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import BmiCard from './BmiCard.svelte';
  import ProgramCard from './ProgramCard.svelte';

  const source = new Source(async () => {
    const [programs, { bmi }, { plan }] = await Promise.all([
      call('program_list'),
      call('personal_get'),
      call('coach_get'),
    ]);
    return { programs, bmi, hasPlan: plan !== null };
  });
</script>

<Screen title={t('program.title')}>
  <Loaded {source}>
    {#snippet children({ programs, bmi, hasPlan })}
      <BmiCard {bmi} />
      <ul class="flex flex-col gap-3">
        {#each programs as program (program.key)}<li><ProgramCard {program} /></li>{/each}
      </ul>
      <LinkRows
        rows={[
          ...(hasPlan
            ? [{ label: t('coach.plan'), icon: 'calendar' as const, route: { name: 'coach' as const } }]
            : []),
          {
            label: t('personal.title'),
            note: t('personal.note'),
            icon: 'target',
            route: { name: 'personal' },
          },
        ]}
      />
      <p class="text-sm text-muted">{t('program.careful')}</p>
    {/snippet}
  </Loaded>
</Screen>
