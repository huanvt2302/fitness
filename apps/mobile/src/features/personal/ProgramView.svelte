<script lang="ts">
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { Source } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call, type CoachDraft, type Program, type ProgramKey } from '../../lib/ipc';
  import Proposal from '../coach/Proposal.svelte';

  let { key }: { key: ProgramKey } = $props();
  const source = new Source(async () => {
    const [programs, { profile }, { plan }] = await Promise.all([
      call('program_list'),
      call('personal_get'),
      call('coach_get'),
    ]);
    const program = programs.find((one) => one.key === key);
    return program && { draft: draft(program), profile, hasPlan: plan !== null };
  });

  /** Saved like a plan of the AI, with names in the language of the app. */
  const draft = ({ days }: Program): CoachDraft => ({
    summary: t(`program.${key}.about`),
    progression: t('program.progression'),
    days: days.map(({ weekday, kind, exercises }) => ({
      weekday,
      name: t(`program.day.${kind}`),
      focus: t(`program.day.${kind}.focus`),
      exercises,
    })),
  });
</script>

<Screen title={t(`program.${key}`)}>
  <Loaded {source}>
    {#snippet children({ draft, profile, hasPlan })}
      <Proposal {draft} {profile} {hasPlan} careful={t('program.careful')} />
    {/snippet}
  </Loaded>
</Screen>
