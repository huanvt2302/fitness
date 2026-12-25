<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Checkbox from '../../lib/components/Checkbox.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { fieldText } from '../../lib/errors';
  import { t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { me } from '../../lib/me.svelte';
  import { router } from '../../lib/router.svelte';
  import { session } from '../../lib/session.svelte';
  import { signOut } from '../../lib/signOut';

  const action = new Action();
  const leaving = new Action();
  let username = $state('');
  let displayName = $state('');
  let birthDate = $state('');
  let acceptsTerms = $state(false);

  const create = () =>
    action.run(async () => {
      const profile = await call('profile_create', { username, displayName, birthDate, acceptsTerms });
      await session.enter('SIGNED_IN');
      me.set(profile);
    });
</script>

<Screen title={t('new.title')} back={false}>
  <Form {action} shown={['username', 'displayName', 'birthDate', 'acceptsTerms']} onsubmit={create}>
    <Field
      label={t('new.username')}
      hint={t('new.username.hint')}
      bind:value={username}
      error={fieldText(action.error, 'username')}
      autocomplete="username"
      plain
    />
    <Field
      label={t('new.displayName')}
      hint={t('new.displayName.hint')}
      bind:value={displayName}
      error={fieldText(action.error, 'displayName')}
      autocomplete="nickname"
    />
    <Field
      label={t('new.birthDate')}
      hint={t('new.birthDate.hint')}
      bind:value={birthDate}
      error={fieldText(action.error, 'birthDate')}
      type="date"
      autocomplete="bday"
    />
    <p>{t('new.audience')}</p>
    <div>
      <Button kind="quiet" onclick={() => router.push({ name: 'terms' })}>{t('new.terms.read')}</Button>
      <Checkbox
        label={t('new.terms.accept')}
        bind:checked={acceptsTerms}
        error={fieldText(action.error, 'acceptsTerms')}
      />
    </div>
    <Button kind="primary" type="submit" busy={action.busy}>{t('new.create')}</Button>
  </Form>
  <ErrorBox error={leaving.error} />
  <Button kind="quiet" busy={leaving.busy} onclick={() => signOut(leaving)}>{t('new.signOut')}</Button>
  <Button kind="quiet" onclick={() => router.push({ name: 'delete', what: 'account' })}>
    {t('delete.account')}
  </Button>
</Screen>
