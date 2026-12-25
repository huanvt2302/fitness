<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { addDays, localDay, localTime, moment, offsetAt, today } from '../../lib/dates';
  import { fieldText } from '../../lib/errors';
  import { groups } from '../../lib/groups.svelte';
  import { t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { router } from '../../lib/router.svelte';
  import { wrong } from '../../lib/values';

  /** Opened for a new event, or from an event that is known. */
  let { groupId, id }: { groupId: string; id: string | null } = $props();
  const action = new Action();
  const old = untrack(() => groups.get(groupId)?.group.events.find((event) => event.id === id));
  const offset = old ? offsetAt(old.startsAtMs) : 0;
  let title = $state(old?.title ?? '');
  let day = $state(old ? localDay(old.startsAtMs, offset) : addDays(today(), 1));
  let time = $state(old ? localTime(old.startsAtMs, offset) : '18:00');
  let place = $state(old?.place ?? '');
  let note = $state(old?.note ?? '');

  const save = () =>
    action.run(async () => {
      const screen = router.screen;
      if (!day || !time) throw wrong('startsAt', 'required');
      const words = { title, place, note, startsAtMs: moment(day, time).ms };
      await groups.change(groupId, call('event_save', { groupId, eventId: id, ...words }));
      await router.close(screen);
      notice.show(t('app.saved'));
    });
</script>

<Screen title={t(id ? 'event.edit' : 'event.new')}>
  <Form {action} shown={['title', 'startsAt', 'place', 'note']} onsubmit={save}>
    <Field label={t('event.name')} bind:value={title} error={fieldText(action.error, 'title')} />
    <Field label={t('event.day')} type="date" bind:value={day} error={fieldText(action.error, 'startsAt')} />
    <Field label={t('event.time')} type="time" bind:value={time} />
    <Field
      label={t('event.place')}
      hint={t('activity.optional')}
      bind:value={place}
      error={fieldText(action.error, 'place')}
    />
    <Field
      label={t('event.note')}
      hint={t('activity.optional')}
      bind:value={note}
      error={fieldText(action.error, 'note')}
      multiline
    />
    <p>{t('event.seen')}</p>
    <Button kind="primary" type="submit" busy={action.busy}>{t(id ? 'app.save' : 'event.new')}</Button>
  </Form>
</Screen>
