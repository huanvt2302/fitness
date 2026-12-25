<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Choices from '../../lib/components/Choices.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { addDays, today } from '../../lib/dates';
  import { fieldText, hasField } from '../../lib/errors';
  import { groups } from '../../lib/groups.svelte';
  import { t } from '../../lib/i18n';
  import { call, type ChallengeKind } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { wrong } from '../../lib/values';
  import { readTarget } from '../progress/goals';
  import { goalKind, KINDS } from './texts';

  let { groupId }: { groupId: string } = $props();
  const action = new Action();
  let title = $state('');
  let kind = $state<ChallengeKind>('WORKOUTS');
  let target = $state('');
  let start = $state(today());
  let end = $state(addDays(today(), 27));

  /** The general texts of these fields are about plans and weekly goals. */
  const RANGES = {
    target: 'challenge.target.range',
    startDate: 'challenge.start.range',
    endDate: 'challenge.end.range',
  } as const;
  const rangeText = (field: keyof typeof RANGES) =>
    action.error && hasField(action.error, field, 'outOfRange')
      ? t(RANGES[field])
      : fieldText(action.error, field);

  const save = () =>
    action.run(async () => {
      const screen = router.screen;
      if (!start) throw wrong('startDate', 'required');
      if (!end) throw wrong('endDate', 'required');
      const request = { groupId, title, kind, startDate: start, endDate: end };
      await groups.change(
        groupId,
        call('challenge_create', { ...request, target: readTarget(goalKind[kind], target) }),
      );
      await router.close(screen);
    });
</script>

<Screen title={t('challenge.new')}>
  <Form {action} shown={['title', 'target', 'startDate', 'endDate']} onsubmit={save}>
    <Field label={t('challenge.name')} bind:value={title} error={fieldText(action.error, 'title')} />
    <Choices
      label={t('challenge.kind')}
      options={KINDS.map((value) => ({ value, label: t(`challenge.${value}`) }))}
      bind:value={kind}
    />
    <Field
      label={t(`challenge.target.${kind}`)}
      bind:value={target}
      error={rangeText('target')}
      inputmode={kind === 'RUN_DISTANCE' ? 'decimal' : 'numeric'}
    />
    <Field label={t('challenge.start')} type="date" bind:value={start} error={rangeText('startDate')} />
    <Field label={t('challenge.end')} type="date" bind:value={end} error={rangeText('endDate')} />
    <p>{t('challenge.fixed')}</p>
    <Button kind="primary" type="submit" busy={action.busy}>{t('challenge.new')}</Button>
  </Form>
</Screen>
