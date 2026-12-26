<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Choices from '../../lib/components/Choices.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Select from '../../lib/components/Select.svelte';
  import Weekdays from '../../lib/components/Weekdays.svelte';
  import { fieldText } from '../../lib/errors';
  import { currentLanguage, t } from '../../lib/i18n';
  import {
    call,
    type CoachDraft,
    type CoachEquipment,
    type CoachGoal,
    type CoachLevel,
    type CoachProfile,
  } from '../../lib/ipc';
  import { readNumber, readThousands, writeThousands, wrong } from '../../lib/values';
  import Proposal from './Proposal.svelte';

  let props: { profile: CoachProfile | null; hasPlan: boolean } = $props();
  const { profile: old, hasPlan } = untrack(() => ({ ...props }));

  const GOALS: CoachGoal[] = ['FITNESS', 'MUSCLE', 'STRENGTH', 'LOSE_WEIGHT'];
  const LEVELS: CoachLevel[] = ['BEGINNER', 'INTERMEDIATE', 'ADVANCED'];
  const EQUIPMENT: CoachEquipment[] = ['GYM', 'DUMBBELLS', 'BODY_WEIGHT'];

  const action = new Action();
  let weight = $state(writeThousands(old?.weightG ?? null));
  let height = $state(old ? String(old.heightCm) : '');
  let goal = $state<CoachGoal>(old?.goal ?? 'FITNESS');
  let level = $state<CoachLevel>(old?.level ?? 'BEGINNER');
  let equipment = $state<CoachEquipment>(old?.equipment ?? 'GYM');
  let minutes = $state(String(old?.minutes ?? 45));
  let weekdays = $state(old?.weekdays ?? [1, 3, 5]);
  let draft = $state.raw<CoachDraft>();

  function needed(value: number | null, field: string): number {
    if (value === null) throw wrong(field, 'required');
    return value;
  }

  const ask = () =>
    action.run(async () => {
      if (!weekdays.length) throw wrong('weekdays', 'required');
      draft = await call('coach_ask_plan', {
        profile: {
          weightG: needed(readThousands(weight, 'bodyWeightG'), 'bodyWeightG'),
          heightCm: needed(readNumber(height, 'heightCm'), 'heightCm'),
          goal,
          level,
          equipment,
          minutes: needed(readNumber(minutes, 'minutes'), 'minutes'),
          weekdays: [...weekdays].sort(),
        },
        language: currentLanguage(),
      });
    });
</script>

{#if draft}
  <Proposal {draft} {hasPlan} change={() => (draft = undefined)} />
{:else}
  <Form {action} shown={['bodyWeightG', 'heightCm', 'minutes', 'weekdays']} onsubmit={ask}>
    <Field
      label={t('coach.weight')}
      bind:value={weight}
      error={fieldText(action.error, 'bodyWeightG')}
      inputmode="decimal"
    />
    <Field
      label={t('coach.height')}
      bind:value={height}
      error={fieldText(action.error, 'heightCm')}
      inputmode="numeric"
    />
    <Select
      label={t('coach.goal')}
      options={GOALS.map((value) => ({ value, label: t(`coach.goal.${value}`) }))}
      bind:value={goal}
    />
    <Choices
      label={t('coach.level')}
      options={LEVELS.map((value) => ({
        value,
        label: t(`coach.level.${value}`),
        hint: t(`coach.level.${value}.hint`),
      }))}
      bind:value={level}
    />
    <Choices
      label={t('coach.equipment')}
      options={EQUIPMENT.map((value) => ({ value, label: t(`coach.equipment.${value}`) }))}
      bind:value={equipment}
    />
    <Weekdays
      label={t('coach.weekdays')}
      hint={t('coach.weekdays.hint')}
      bind:value={weekdays}
      error={fieldText(action.error, 'weekdays')}
    />
    <Field
      label={t('coach.minutes')}
      bind:value={minutes}
      error={fieldText(action.error, 'minutes')}
      inputmode="numeric"
    />
    <p class="text-sm text-muted">{t('coach.ask.sent')}</p>
    <p class="text-sm text-muted">{t('coach.careful')}</p>
    <Button kind="primary" icon="star" type="submit" busy={action.busy}>{t('coach.ask')}</Button>
    <p role="status" class="text-muted">{action.busy ? t('coach.asking') : ''}</p>
  </Form>
{/if}
