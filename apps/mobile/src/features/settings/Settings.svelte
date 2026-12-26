<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import LinkRows from '../../lib/components/LinkRows.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { me } from '../../lib/me.svelte';
  import { session } from '../../lib/session.svelte';
  import { signOut } from '../../lib/signOut';
  import Appearance from './Appearance.svelte';
  import PrivacyChoices from './PrivacyChoices.svelte';

  const loading = new Action();
  const leaving = new Action();
  const reading = new Action();
  const policy = () => reading.run(async () => void (await call('phone_page_open', { page: 'POLICY' })));
  const load = () => loading.read(() => me.load());
  let isAdmin = $state(false);
  /** Without an answer the screen has no such row. The server checks every request anyway. */
  const readRole = () => new Action().read(async () => void ({ isAdmin } = await call('coach_service')));

  onMount(() => {
    void load();
    void readRole();
  });
</script>

<Screen title={t('settings.title')}>
  <Section title={t('settings.privacy')}>
    <ErrorBox error={loading.error} retry={me.profile ? undefined : load} busy={loading.busy} />
    {#if me.profile}
      <PrivacyChoices profile={me.profile} {load} loading={loading.busy} />
    {:else if loading.busy}
      <Loading />
    {/if}
    <LinkRows
      rows={[
        { label: t('blocked.title'), icon: 'lock', route: { name: 'people', filter: 'BLOCKED' } },
        { label: t('friends.close'), icon: 'star', route: { name: 'people', filter: 'CLOSE_FRIENDS' } },
      ]}
    />
  </Section>
  <Section title={t('settings.data')}>
    <LinkRows
      rows={[
        { label: t('data.open'), icon: 'list', route: { name: 'data' } },
        { label: t('health.title'), icon: 'HEART', route: { name: 'health' } },
      ]}
    />
  </Section>
  <Section title={t('settings.limits')}>
    <p>{t('settings.limits.does')}</p>
    <p>{t('settings.limits.cannot')}</p>
    <ul class="flex list-disc flex-col gap-1 pl-5">
      <li>{t('settings.limits.1')}</li>
      <li>{t('settings.limits.2')}</li>
      <li>{t('settings.limits.3')}</li>
    </ul>
    <p>{t('settings.limits.offline')}</p>
  </Section>
  <Section title={t('settings.appearance')}>
    <Appearance />
    <LinkRows rows={[{ label: t('widget.title'), icon: 'feed', route: { name: 'widget' } }]} />
  </Section>
  <Section title={t('settings.account')}>
    <LinkRows
      rows={[
        { label: t('terms.title'), icon: 'done', route: { name: 'terms' } },
        { label: t('delete.content'), icon: 'photo', route: { name: 'delete', what: 'content' } },
        { label: t('delete.account'), icon: 'alert', route: { name: 'delete', what: 'account' } },
      ]}
    />
    <ErrorBox error={leaving.error} />
    <Button busy={leaving.busy} onclick={() => signOut(leaving)}>{t('signOut.action')}</Button>
  </Section>
  {#if isAdmin}
    <Section title={t('settings.admin')}>
      <LinkRows rows={[{ label: t('ai.title'), icon: 'star', route: { name: 'ai-admin' } }]} />
    </Section>
  {/if}
  <LinkRows rows={[{ label: t('problems.title'), icon: 'alert', route: { name: 'problems' } }]} />
  {#if session.status?.hasPolicy}
    <ErrorBox error={reading.error} />
    <Button kind="quiet" busy={reading.busy} onclick={policy}>{t('settings.policy')}</Button>
  {/if}
  <p class="text-center text-sm text-muted">{t('app.version')} {session.status?.appVersion}</p>
</Screen>
