<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Avatar from '../../lib/components/Avatar.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import IconButton from '../../lib/components/IconButton.svelte';
  import LinkRows from '../../lib/components/LinkRows.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import SavedNote from '../../lib/components/SavedNote.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { t } from '../../lib/i18n';
  import { me } from '../../lib/me.svelte';
  import { router } from '../../lib/router.svelte';
  import About from '../friends/About.svelte';
  import PersonPosts from '../friends/PersonPosts.svelte';

  const loading = new Action();
  const load = () => loading.read(() => me.load());

  onMount(() => void load());
</script>

<Screen title={t('profile.title')} back={false}>
  {#snippet actions()}
    <IconButton
      icon="settings"
      label={t('profile.settings')}
      onclick={() => void router.push({ name: 'settings' })}
    />
  {/snippet}
  <ErrorBox error={loading.error} retry={load} busy={loading.busy} />
  {#if me.profile}
    {const profile = $derived(me.profile)}
    {#if me.unsure}
      <p role="status" class="rounded-tile bg-soft p-4">{t('app.unsure')}</p>
    {:else}
      <SavedNote savedAtMs={me.savedAtMs} />
    {/if}
    <div class="flex flex-wrap items-center gap-4 card p-5">
      <Avatar user={profile} size={80} alt={t('profile.picture')} />
      <div class="min-w-0">
        <p class="text-2xl font-bold tracking-tight">{profile.displayName}</p>
        <p class="text-muted">@{profile.username}</p>
      </div>
    </div>
    <About bio={profile.bio} activities={profile.preferredActivities} />
    <Button onclick={() => router.push({ name: 'edit-profile' })}>{t('profile.edit')}</Button>
    <LinkRows
      rows={[
        { label: t('friends.title'), icon: 'friends', route: { name: 'friends' } },
        { label: t('journey.title'), icon: 'photo', route: { name: 'journey' } },
      ]}
    />
    <PersonPosts userId={profile.id} title="profile.posts" empty="profile.posts.empty" />
  {:else if loading.busy}
    <Loading />
  {/if}
</Screen>
