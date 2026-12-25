<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { Draft } from '../../lib/draft.svelte';
  import { t } from '../../lib/i18n';
  import { me } from '../../lib/me.svelte';
  import AvatarEditor from './AvatarEditor.svelte';
  import ProfileForm from './ProfileForm.svelte';

  const draft = new Draft();
  const picture = new Action();
  const details = new Action();
  const loading = new Action();
  const load = () => loading.read(() => me.load());

  onMount(() => {
    if (!me.profile) void load();
  });
</script>

<Screen title={t('profile.edit')}>
  <ErrorBox error={loading.error} retry={load} busy={loading.busy} />
  {#if me.profile}
    {#if me.unsure}<p role="status" class="rounded-2xl border border-control p-4">{t('app.unsure')}</p>{/if}
    <AvatarEditor profile={me.profile} {draft} action={picture} busy={details.busy} />
    <ProfileForm profile={me.profile} {draft} action={details} busy={picture.busy} />
  {:else if loading.busy}
    <Loading />
  {/if}
</Screen>
