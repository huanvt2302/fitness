<script lang="ts">
  import type { Action } from '../../lib/action.svelte';
  import Cards from '../../lib/components/Cards.svelte';
  import Field from '../../lib/components/Field.svelte';
  import type { IconName } from '../../lib/components/Icon.svelte';
  import Weekdays from '../../lib/components/Weekdays.svelte';
  import { fieldText } from '../../lib/errors';
  import { t } from '../../lib/i18n';
  import type { CoachEquipment, CoachGoal, CoachLevel, PersonalStep } from '../../lib/ipc';
  import { activityIcon, typeOptions } from '../activity/types';
  import BodyMap from './BodyMap.svelte';
  import type { PersonalForm } from './form';
  import HealthStep from './HealthStep.svelte';
  import { DAYS_FOR, reminderText } from './steps';

  type Props = { step: PersonalStep; form: PersonalForm; action: Action };
  let { step, form = $bindable(), action }: Props = $props();

  const GOALS: [CoachGoal, IconName][] = [
    ['FITNESS', 'HEART'],
    ['MUSCLE', 'STRONG'],
    ['STRENGTH', 'target'],
    ['LOSE_WEIGHT', 'FIRE'],
  ];
  const LEVELS: [CoachLevel, IconName][] = [
    ['BEGINNER', 'star'],
    ['INTERMEDIATE', 'activity'],
    ['ADVANCED', 'chart'],
  ];
  const EQUIPMENT: [CoachEquipment, IconName][] = [
    ['GYM', 'STRONG'],
    ['DUMBBELLS', 'target'],
    ['BODY_WEIGHT', 'profile'],
  ];
  const error = (field: string) => fieldText(action.error, field);
</script>

{#if step === 'GOALS'}
  <Cards
    label={t('personal.GOALS.label')}
    options={GOALS.map(([value, icon]) => ({ value, icon, label: t(`coach.goal.${value}`) }))}
    first={t('personal.main')}
    bind:value={form.goals}
  />
{:else if step === 'LEVEL'}
  <Cards
    single
    label={t('coach.level')}
    options={LEVELS.map(([value, icon]) => ({
      value,
      icon,
      label: t(`coach.level.${value}`),
      hint: t(`coach.level.${value}.hint`),
    }))}
    bind:value={form.level}
  />
{:else if step === 'BODY'}
  <Cards
    single
    label={t('personal.sex')}
    options={(['FEMALE', 'MALE'] as const).map((value) => ({ value, label: t(`personal.sex.${value}`) }))}
    bind:value={form.sex}
  />
  <p class="text-sm text-muted">{t('personal.sex.why')}</p>
  <div class="flex flex-col gap-5 card p-5">
    <Field label={t('personal.age')} bind:value={form.age} error={error('age')} inputmode="numeric" />
    <Field label={t('coach.height')} bind:value={form.height} error={error('heightCm')} inputmode="numeric" />
    <Field
      label={t('coach.weight')}
      bind:value={form.weight}
      error={error('bodyWeightG')}
      inputmode="decimal"
    />
  </div>
  <p class="text-sm text-muted">{t('personal.private')}</p>
{:else if step === 'MUSCLES'}
  <BodyMap bind:value={form.muscles} />
{:else if step === 'ACTIVITIES'}
  <Cards
    label={t('personal.ACTIVITIES.label')}
    options={typeOptions().map((option) => ({ ...option, icon: activityIcon(option.value) }))}
    first={t('personal.main')}
    bind:value={form.activities}
  />
{:else if step === 'EQUIPMENT'}
  <Cards
    single
    label={t('coach.equipment')}
    options={EQUIPMENT.map(([value, icon]) => ({ value, icon, label: t(`coach.equipment.${value}`) }))}
    bind:value={form.equipment}
  />
  <Field label={t('coach.minutes')} bind:value={form.minutes} error={error('minutes')} inputmode="numeric" />
{:else if step === 'SCHEDULE'}
  <Cards
    single
    label={t('personal.often')}
    options={Object.keys(DAYS_FOR).map((value) => ({
      value,
      label: t('personal.often.value', { count: value }),
    }))}
    bind:value={
      () => [String(form.weekdays.length)],
      ([count]) => (form.weekdays = DAYS_FOR[count ?? ''] ?? form.weekdays)
    }
  />
  <div class="card p-5">
    <Weekdays
      label={t('coach.weekdays')}
      hint={t('coach.weekdays.hint')}
      bind:value={form.weekdays}
      error={error('weekdays')}
    />
  </div>
{:else if step === 'REMINDER'}
  <Field label={t('plan.time')} type="time" bind:value={form.time} error={error('localTime')} />
  <Cards
    single
    label={t('personal.reminder')}
    options={[60, 30, 15, 0, null].map((minutes) => ({
      value: minutes === null ? 'NONE' : String(minutes),
      label: reminderText(minutes),
    }))}
    bind:value={form.reminder}
  />
  <p class="text-sm text-muted">{t('personal.reminder.how')}</p>
{:else if step === 'HEALTH'}
  <HealthStep />
{/if}
