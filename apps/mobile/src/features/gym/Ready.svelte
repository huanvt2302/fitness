<script lang="ts">
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { Source } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call, type OccurrenceRef } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { countText, nameOf, titleOf } from './ready';
  import ReadyForm from './ReadyForm.svelte';

  /** `occurrence`: the planned workout, or that of today. */
  let { occurrence }: { occurrence?: OccurrenceRef | undefined } = $props();
  const source = new Source(async () => {
    const [suggestion, personal] = await Promise.all([
      call('gym_suggest', { occurrence: occurrence ?? null }),
      call('personal_get'),
    ]);
    return { suggestion, personal };
  });
  let chosen = $state(0);

  async function other() {
    const workouts = source.value?.suggestion.workouts ?? [];
    const answer = await router.ask({
      title: t('ready.other'),
      text: [],
      choices: workouts.map((workout, i) => ({
        value: String(i),
        label: nameOf(workout),
        hint: workout.kind ? t(`program.day.${workout.kind}.focus`) : countText(workout.exercises.length),
        chosen: i === chosen,
      })),
    });
    if (answer !== undefined) chosen = Number(answer);
  }
</script>

<Screen title={source.value ? titleOf(source.value.suggestion, chosen) : t('activity.GYM')}>
  <Loaded {source}>
    {#snippet children({ suggestion, personal })}
      {const workout = $derived(suggestion.workouts[chosen] ?? suggestion.workouts[0])}
      {#if workout}
        <!-- New values of the person make another workout. An exercise that was only added to the list does not. -->
        {#key JSON.stringify(workout)}
          <ReadyForm
            {workout}
            {personal}
            program={suggestion.program}
            occurrence={suggestion.occurrence}
            other={suggestion.workouts.length > 1 ? other : undefined}
          />
        {/key}
      {/if}
    {/snippet}
  </Loaded>
</Screen>
