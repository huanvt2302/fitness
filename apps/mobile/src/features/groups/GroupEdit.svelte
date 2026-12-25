<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { fieldText } from '../../lib/errors';
  import { groups } from '../../lib/groups.svelte';
  import { t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { router } from '../../lib/router.svelte';

  /** Opened for a new group, or from the menu of a group that is known. */
  let { id }: { id: string | null } = $props();
  const action = new Action();
  let name = $state(untrack(() => (id && groups.get(id)?.group.name) || ''));

  const save = () =>
    action.run(async () => {
      const screen = router.screen;
      if (id) {
        await groups.change(id, call('group_rename', { groupId: id, name }));
        await router.close(screen);
        notice.show(t('app.saved'));
      } else {
        const group = await groups.create(name);
        await router.close(screen, { name: 'group', id: group.id });
      }
    });
</script>

<Screen title={t(id ? 'group.rename' : 'group.new')}>
  <Form {action} shown={['name']} onsubmit={save}>
    <Field
      label={t('group.name')}
      hint={t('group.name.hint')}
      bind:value={name}
      error={fieldText(action.error, 'name')}
    />
    <Button kind="primary" type="submit" busy={action.busy}>{t(id ? 'app.save' : 'group.new')}</Button>
  </Form>
</Screen>
