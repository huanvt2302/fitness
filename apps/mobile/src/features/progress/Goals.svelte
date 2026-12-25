<script lang="ts">
  import Button from '../../lib/components/Button.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { Source } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import GoalCard from './GoalCard.svelte';
  import { KINDS } from './goals';
  import HabitCard from './HabitCard.svelte';
  import HabitForm from './HabitForm.svelte';

  const source = new Source(() => call('goal_list'));
  let adding = $state(false);
</script>

<Screen title={t('goals.title')}>
  <Loaded {source}>
    {#snippet children({ today, goals, habits })}
      <Section title={t('goals.section')}>
        {#each KINDS as kind (kind)}
          <GoalCard {kind} goal={goals.find((goal) => goal.kind === kind)} />
        {/each}
      </Section>
      <Section title={t('habits.section')}>
        {#each habits as habit (habit.id)}<HabitCard {habit} {today} />{/each}
        {#if !habits.length}<Empty text={t('habits.empty')} />{/if}
        {#if adding}
          <HabitForm saved={() => (adding = false)} />
        {:else}
          <Button onclick={() => (adding = true)}>{t('habits.new')}</Button>
        {/if}
      </Section>
    {/snippet}
  </Loaded>
</Screen>
