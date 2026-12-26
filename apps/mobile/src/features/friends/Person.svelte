<script lang="ts">
  import { onMount, untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Avatar from '../../lib/components/Avatar.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { t } from '../../lib/i18n';
  import { call, commandError, type Relationship, type UserProfile } from '../../lib/ipc';
  import { posts } from '../../lib/posts.svelte';
  import About from './About.svelte';
  import PersonActions from './PersonActions.svelte';
  import PersonPosts from './PersonPosts.svelte';

  let { id }: { id: string } = $props();

  const loading = new Action();
  let profile = $state.raw<UserProfile>();
  /** A change failed and the server has not said yet what is true now. */
  let unsure = $state(false);
  let changes = 0;
  const kind = $derived(profile?.relationship.kind);

  /** Only friends see each other's posts, so an open post of this person closes with the friendship. */
  function show(now: UserProfile | undefined) {
    profile = now;
    unsure = false;
    if (kind !== 'FRIEND' && kind !== 'MYSELF') posts.removeBy(id);
  }

  async function load() {
    await loading.readLast(async () => {
      const before = changes;
      // Asked before the last change, so it can be older.
      const isOld = () => before !== changes;
      try {
        const now = await call('profile_get', { userId: id });
        if (!isOld()) show(now);
      } catch (error) {
        if (isOld()) return;
        if (commandError(error).code === 'NOT_FOUND') show(undefined);
        throw error;
      }
    });
  }

  /**
   * Without an answer, only the server knows the relationship. After a block it answers "not found", so the
   * screen shows the state from the answer to the change.
   */
  async function changed(relationship?: Relationship) {
    changes++;
    if (!relationship) unsure = true;
    if (profile && relationship) {
      show({ ...profile, relationship, bio: null, preferredActivities: [] });
    }
    if (relationship?.kind !== 'BLOCKED') await load();
    posts.changed();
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
    <div class="flex flex-wrap items-center gap-4 card p-5">
      <Avatar
        user={kind === 'BLOCKED' ? { ...profile.user, avatarVersion: null } : profile.user}
        size={80}
        alt={t('person.picture', { name: profile.user.displayName })}
      />
      <div class="min-w-0">
        <p class="font-semibold">@{profile.user.username}</p>
        <p role="status" class="text-muted">{t(`relationship.${unsure ? 'unsure' : kind}`)}</p>
      </div>
    </div>
    {#if kind === 'FRIEND' || kind === 'MYSELF'}
      <About bio={profile.bio} activities={profile.preferredActivities} />
    {:else if kind !== 'BLOCKED'}
      <p class="flex gap-2 text-muted">{t('person.private')}</p>
    {/if}
    <PersonActions user={profile.user} relationship={profile.relationship} {unsure} {changed} />
    {#if kind === 'FRIEND' || kind === 'MYSELF'}<PersonPosts userId={id} />{/if}
  {:else if loading.busy}
    <Loading />
  {/if}
</Screen>
