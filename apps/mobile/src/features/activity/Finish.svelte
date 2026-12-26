<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Checkbox from '../../lib/components/Checkbox.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import { fieldText } from '../../lib/errors';
  import { fitness } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { readThousands } from '../../lib/values';
  import Length, { lengthText, readLength } from './Length.svelte';
  import type { Timed } from './open';

  const LONG_MS = 12 * 3_600_000;

  let { session, readAt, cancel }: Timed & { cancel: () => void } = $props();
  const action = new Action();
  const place = router.screen;
  // Forms keep what was typed, so later answers do not change them.
  const start = untrack(() => session);
  const running = untrack(() => (start.state === 'RECORDING' ? performance.now() - readAt : 0));
  const measured = lengthText(start.activeMs + running);
  let title = $state(start.title ?? '');
  let notes = $state('');
  let distance = $state('');
  let length = $state({ ...measured });
  let correct = $state(start.timeUncertain || start.activeMs + running > LONG_MS);
  const corrected = $derived(
    correct && (length.hours !== measured.hours || length.minutes !== measured.minutes),
  );

  const save = () =>
    action.run(async () => {
      const { activity } = await call('session_finish', {
        sessionId: start.sessionId,
        title: title.trim() || null,
        notes: notes.trim() || null,
        activeMs: corrected ? readLength(length) : null,
        distanceM: start.source === 'GYM' ? null : readThousands(distance, 'distanceM'),
      });
      await router.close(place, { name: 'activity-view', id: activity.id, finished: true });
      fitness.changed();
    });
</script>

<Form {action} shown={['title', 'notes', 'distanceM', 'activeMs']} onsubmit={save}>
  <Field
    label={t('activity.name')}
    hint={t('activity.optional')}
    bind:value={title}
    error={fieldText(action.error, 'title')}
  />
  {#if start.source !== 'GYM'}
    <Field
      label={t('activity.distance')}
      hint={t('activity.optional')}
      bind:value={distance}
      error={fieldText(action.error, 'distanceM')}
      inputmode="decimal"
    />
  {/if}
  <Field
    label={t('activity.notes')}
    hint={t('activity.notes.hint')}
    bind:value={notes}
    error={fieldText(action.error, 'notes')}
    multiline
  />
  <Checkbox label={t('session.correct')} bind:checked={correct} />
  {#if correct}<Length bind:value={length} error={fieldText(action.error, 'activeMs')} />{/if}
  <Button kind="primary" type="submit" busy={action.busy}>{t('session.save')}</Button>
  <Button kind="quiet" onclick={cancel}>{t('app.back')}</Button>
</Form>
