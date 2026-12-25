<script lang="ts">
  import { onMount, untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Avatar from '../../lib/components/Avatar.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { t } from '../../lib/i18n';
  import { call, type Relationship, type UserProfile } from '../../lib/ipc';
  import { posts } from '../../lib/posts.svelte';
  import About from './About.svelte';
  import PersonActions from './PersonActions.svelte';
  import PersonPosts from './PersonPosts.svelte';

  let { id }: { id: string } = $props();

  const loading = new Action();
  let profile = $state.raw<UserProfile>();
  const kind = $derived(profile?.relationship.kind);

  const load = () =>
    loading.run(async () => {
      profile = await call('profile_get', { userId: id });
    });

  /** After a block the server answers "not found", so the screen shows the state from the answer to the change. */
  async function changed(relationship: Relationship) {
    if (!profile) return;
    profile = { ...profile, relationship, bio: null, preferredActivities: [] };
    posts.changed();
    if (relationship.kind !== 'BLOCKED') await load();
  }

  onMount(() => untrack(() => void load()));
</script>

<Screen title={profile?.user.displayName ?? t('person.title')}>
  <ErrorBox
    error={loading.error}
    retry={loading.error?.code === 'NOT_FOUND' ? undefined : load}
    busy={loading.busy}
  />
  {#if profile && kind}
    <div class="flex items-center gap-4">
      <Avatar
        user={kind === 'BLOCKED' ? { ...profile.user, avatarVersion: null } : profile.user}
        size={80}
        alt={t('person.picture', { name: profile.user.displayName })}
      />
      <div class="min-w-0">
        <p class="font-semibold">@{profile.user.username}</p>
        <p role="status" class="text-muted">{t(`relationship.${kind}`)}</p>
      </div>
    </div>
    {#if kind === 'FRIEND' || kind === 'MYSELF'}
      <About bio={profile.bio} activities={profile.preferredActivities} />
    {:else if kind !== 'BLOCKED'}
      <p class="flex gap-2 text-muted">{t('person.private')}</p>
    {/if}
    <PersonActions user={profile.user} relationship={profile.relationship} {changed} />
    {#if kind === 'FRIEND' || kind === 'MYSELF'}<PersonPosts userId={id} />{/if}
  {:else if loading.busy}
    <Loading />
  {/if}
</Screen>
