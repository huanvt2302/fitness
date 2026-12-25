<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { fieldText } from '../../lib/errors';
  import { formatTime, t } from '../../lib/i18n';
  import { call, type Invite } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { people } from '../../lib/people.svelte';
  import { router } from '../../lib/router.svelte';

  const using = new Action();
  const creating = new Action();
  let code = $state('');
  let invite = $state.raw<Invite>();

  /** The server gives one answer for every code that cannot be used. */
  const codeError = $derived(
    using.error?.code === 'NOT_FOUND' ? t('invite.unusable') : fieldText(using.error, 'code'),
  );

  async function use() {
    await using.run(async () => {
      const screen = router.screen;
      const { user } = await call('invite_accept', { code });
      await router.close(screen, { name: 'person', id: user.id });
      notice.show(t('person.nowFriends', { name: user.displayName }));
    });
    // Also after an unclear result, so that the list shows whether it worked.
    people.changed();
  }

  const create = () =>
    creating.run(async () => {
      invite = await call('invite_create');
    });

  async function cancelAll() {
    const text = [t('invite.cancelAll.text')];
    if (!(await router.confirm(t('invite.cancelAll.title'), text, t('invite.cancelAll')))) return;
    await creating.run(async () => {
      await call('invite_cancel_all');
      invite = undefined;
      notice.show(t('invite.cancelled'));
    });
  }
</script>

<Screen title={t('invite.title')}>
  <Section title={t('invite.enter')}>
    <Form
      action={using}
      shown={['code']}
      errorText={using.error && codeError ? t('error.validation') : undefined}
      onsubmit={use}
    >
      <Field
        label={t('invite.code')}
        hint={t('invite.enter.hint')}
        bind:value={code}
        error={codeError}
        plain
      />
      <Button kind="primary" type="submit" busy={using.busy}>{t('invite.use')}</Button>
    </Form>
  </Section>
  <Section title={t('invite.create.title')}>
    <p>{t('invite.create.note')}</p>
    <ErrorBox error={creating.error} />
    <div role="status">
      {#if invite}
        <div class="flex flex-col gap-2 rounded-2xl bg-accent-soft p-4 text-accent-ink">
          <p class="font-semibold">{t('invite.yours')}</p>
          <!-- TalkBack reads the code one character at a time. -->
          <p class="sr-only">{invite.code.split('').join(' ')}</p>
          <p class="font-mono text-2xl font-bold tracking-widest select-all" aria-hidden="true">
            {invite.code}
          </p>
          <p>{t('invite.expires', { time: formatTime(invite.expiresAtMs) })}</p>
        </div>
      {/if}
    </div>
    <Button icon="code" busy={creating.busy} onclick={create}>{t('invite.create')}</Button>
    <Button kind="quiet" busy={creating.busy} onclick={cancelAll}>{t('invite.cancelAll')}</Button>
  </Section>
</Screen>
