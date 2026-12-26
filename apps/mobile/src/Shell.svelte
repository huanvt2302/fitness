<script lang="ts">
  import { onMount } from 'svelte';

  import Activity from './features/activity/Activity.svelte';
  import Coach from './features/coach/Coach.svelte';
  import NewProfile from './features/auth/NewProfile.svelte';
  import Terms from './features/auth/Terms.svelte';
  import Welcome from './features/auth/Welcome.svelte';
  import Compose from './features/feed/Compose.svelte';
  import EditPost from './features/feed/EditPost.svelte';
  import FitnessScreen from './features/FitnessScreen.svelte';
  import GroupsScreen from './features/GroupsScreen.svelte';
  import Feed from './features/feed/Feed.svelte';
  import PostView from './features/feed/PostView.svelte';
  import ReportForm from './features/feed/ReportForm.svelte';
  import Friends from './features/friends/Friends.svelte';
  import Invite from './features/friends/Invite.svelte';
  import PeopleScreen from './features/friends/PeopleScreen.svelte';
  import Person from './features/friends/Person.svelte';
  import Search from './features/friends/Search.svelte';
  import EditProfile from './features/profile/EditProfile.svelte';
  import Profile from './features/profile/Profile.svelte';
  import AppearanceScreen from './features/settings/AppearanceScreen.svelte';
  import AccountScreen from './features/settings/AccountScreen.svelte';
  import DeleteData from './features/settings/DeleteData.svelte';
  import PrivacyScreen from './features/settings/PrivacyScreen.svelte';
  import ProblemsScreen from './features/data/ProblemsScreen.svelte';
  import ScreenFailed from './features/data/ScreenFailed.svelte';
  import RunBar from './features/run/RunBar.svelte';
  import Settings from './features/settings/Settings.svelte';
  import ClockStrip from './lib/components/ClockStrip.svelte';
  import NoticeBar from './lib/components/NoticeBar.svelte';
  import QuestionDialog from './lib/components/QuestionDialog.svelte';
  import TabBar from './lib/components/TabBar.svelte';
  import { figure } from './lib/figure.svelte';
  import { fitness } from './lib/fitness.svelte';
  import { health } from './lib/health.svelte';
  import { call, type SessionState } from './lib/ipc';
  import { notice } from './lib/notice.svelte';
  import { router, type FitnessRoute, type GroupRoute, type Route } from './lib/router.svelte';
  import { run } from './lib/run.svelte';

  let { state }: { state: SessionState } = $props();

  onMount(() => {
    run.watch();
    void health.automatic();
    if (state === 'SIGNED_IN') void welcome();
  });

  /** The pictures follow every change of the values, also one that a file brought. */
  $effect(() => {
    void fitness.version;
    if (state === 'SIGNED_IN') void figure.load();
  });

  /** The personal steps open once by themselves. Without an answer, the training screen offers them. */
  async function welcome() {
    const view = await call('personal_get').catch(() => undefined);
    if (view?.step !== null || run.open || router.stack.length > 1) return;
    await router.push({ name: 'personalize', step: 'GOALS' });
  }

  const TABS = ['activity', 'coach', 'feed', 'profile'];
  /** A run belongs to the open account, not to the session, so it can be finished after signing out. */
  const RUNNING = ['run', 'run-battery'];
  const GROUPS: Route['name'][] = [
    'groups',
    'group',
    'group-edit',
    'group-people',
    'challenge',
    'challenge-new',
    'event',
    'event-edit',
    'notifications',
    'journey',
    'widget',
  ] satisfies GroupRoute['name'][];
  const isGroupRoute = (route: Route): route is GroupRoute => GROUPS.includes(route.name);
  const question = $derived(router.current.dialog?.question);
  const tabs = $derived(state === 'SIGNED_IN' && TABS.includes(router.screen.route.name));
  /** The Activity tab shows the run itself. */
  const bar = $derived(
    state === 'SIGNED_IN' ? tabs && router.screen.route.name !== 'activity' : router.stack.length === 1,
  );
  /** Something floats above the edge of the screen and needs a distance from it. */
  const floating = $derived(tabs || bar || notice.content !== undefined);
</script>

<div class="flex min-h-dvh flex-col overflow-x-clip" style:padding-top="env(safe-area-inset-top)">
  <!-- Screens below the open one stay as they are, so going back keeps the place and the typed text. -->
  {#each router.stack.filter((item) => !item.dialog) as { id, route } (id)}
    {const open = $derived(id === router.screen.id)}
    <div
      class="flex flex-1 flex-col {route.name === 'personalize' ? 'animate-step' : 'animate-screen'}"
      hidden={!open}
      data-current={open || undefined}
      inert={!open || question !== undefined}
    >
      <svelte:boundary>
        {#if route.name === 'terms'}<Terms />
        {:else if route.name === 'appearance'}<AppearanceScreen />
        {:else if route.name === 'problems'}<ProblemsScreen />
        {:else if RUNNING.includes(route.name)}<FitnessScreen route={route as FitnessRoute} />
        {:else if state === 'SIGNED_OUT'}<Welcome />
        {:else if state === 'NEEDS_PROFILE' && route.name !== 'delete'}<NewProfile />
        {:else if route.name === 'feed'}<Feed />
        {:else if route.name === 'friends'}<Friends />
        {:else if route.name === 'activity'}<Activity />
        {:else if route.name === 'coach'}<Coach />
        {:else if route.name === 'profile'}<Profile />
        {:else if route.name === 'compose'}<Compose group={route.group} />
        {:else if route.name === 'post'}<PostView id={route.id} />
        {:else if route.name === 'edit-post'}<EditPost id={route.id} />
        {:else if route.name === 'report'}<ReportForm kind={route.kind} id={route.id} />
        {:else if route.name === 'search'}<Search />
        {:else if route.name === 'invite'}<Invite />
        {:else if route.name === 'person'}<Person id={route.id} />
        {:else if route.name === 'people'}<PeopleScreen filter={route.filter} />
        {:else if route.name === 'edit-profile'}<EditProfile />
        {:else if route.name === 'settings'}<Settings />
        {:else if route.name === 'privacy'}<PrivacyScreen />
        {:else if route.name === 'account'}<AccountScreen />
        {:else if route.name === 'delete'}<DeleteData what={route.what} />
        {:else if isGroupRoute(route)}<GroupsScreen {route} />
        {:else}<FitnessScreen {route} />
        {/if}
        {#snippet failed(error, reset)}<ScreenFailed {error} {reset} />{/snippet}
      </svelte:boundary>
    </div>
  {/each}
  <!-- The space beside the floating bars belongs to the screen below. -->
  <div
    class="pointer-events-none sticky bottom-0 z-10 flex flex-col gap-2 *:pointer-events-auto {floating
      ? 'bg-linear-to-t from-ground from-35% to-transparent pt-3'
      : ''}"
    style:padding-bottom={floating ? 'calc(0.75rem + env(safe-area-inset-bottom))' : undefined}
    inert={question !== undefined}
  >
    <NoticeBar />
    {#if bar}<RunBar />{/if}
    {#if tabs}<TabBar />{/if}
  </div>
</div>
<ClockStrip />
{#if question}<QuestionDialog {question} />{/if}
