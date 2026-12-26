<script lang="ts">
  import { formatNumber, t, weekdayName } from '../../lib/i18n';
  import type { CoachReviewBody } from '../../lib/ipc';
  import { kilograms, setText } from '../../lib/values';
  import { builtInName, targetText } from './texts';

  /** Every value that a request for a review sends, in words. */
  let { sent, service }: { sent: CoachReviewBody; service: string } = $props();
  const sets = (list: CoachReviewBody['exercises'][number]['sets']) =>
    list.length ? list.map(setText).join('; ') : t('coach.sent.none');
</script>

<details class="rounded-2xl border border-line bg-surface p-4">
  <summary class="min-h-6 font-medium">{t('coach.sent.title')}</summary>
  <div class="mt-3 flex flex-col gap-2 text-sm">
    <p>{t('coach.sent.to', { service })}</p>
    {#if sent.profile}
      <p>
        {[
          `${formatNumber(sent.profile.heightCm)} cm`,
          kilograms(sent.profile.weightG),
          t(`coach.goal.${sent.profile.goal}`),
          t(`coach.level.${sent.profile.level}`),
          t(`coach.equipment.${sent.profile.equipment}`),
          t('coach.sent.minutes', { count: sent.profile.minutes }),
          ...sent.profile.weekdays.map(weekdayName),
        ].join(', ')}
      </p>
    {/if}
    <p>{t('coach.sent.length', { count: sent.minutes })}</p>
    <p>{t('coach.done', { done: sent.done, planned: sent.planned })}</p>
    <ul class="flex flex-col gap-2">
      {#each sent.exercises as exercise (exercise.exercise)}
        <li>
          <p class="font-medium">{builtInName(exercise.exercise)} ({t(`muscle.${exercise.muscleGroup}`)})</p>
          <p>
            {t('coach.sent.target')}: {targetText(
              exercise.targetSets,
              exercise.targetReps,
              exercise.restSeconds,
            )}
          </p>
          <p>{t('coach.sent.sets')}: {sets(exercise.sets)}</p>
          <p>{t('coach.sent.before')}: {sets(exercise.lastSets)}</p>
        </li>
      {/each}
    </ul>
    <p>{t('coach.sent.not')}</p>
  </div>
</details>
