<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import LinkRows from '../../lib/components/LinkRows.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { t } from '../../lib/i18n';
  import { me } from '../../lib/me.svelte';
  import PrivacyChoices from './PrivacyChoices.svelte';

  const loading = new Action();
  const load = () => loading.read(() => me.load());

  onMount(() => void load());
</script>

<Screen title={t('settings.privacy')}>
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
</Screen>
