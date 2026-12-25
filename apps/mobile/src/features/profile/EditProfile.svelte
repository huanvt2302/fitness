<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { t } from '../../lib/i18n';
  import { me } from '../../lib/me.svelte';
  import AvatarEditor from './AvatarEditor.svelte';
  import ProfileForm from './ProfileForm.svelte';

  const loading = new Action();
  const load = () => loading.run(() => me.load());

  onMount(() => {
    if (!me.profile) void load();
  });
</script>

<Screen title={t('profile.edit')}>
  <ErrorBox error={loading.error} retry={load} busy={loading.busy} />
  {#if me.profile}
    <AvatarEditor profile={me.profile} />
    <ProfileForm profile={me.profile} />
  {:else if loading.busy}
    <Loading />
  {/if}
</Screen>
