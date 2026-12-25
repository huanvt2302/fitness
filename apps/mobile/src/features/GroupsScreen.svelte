<script lang="ts">
  import type { GroupRoute } from '../lib/router.svelte';
  import Challenge from './groups/Challenge.svelte';
  import ChallengeNew from './groups/ChallengeNew.svelte';
  import Event from './groups/Event.svelte';
  import EventEdit from './groups/EventEdit.svelte';
  import Group from './groups/Group.svelte';
  import GroupEdit from './groups/GroupEdit.svelte';
  import GroupPeople from './groups/GroupPeople.svelte';
  import Groups from './groups/Groups.svelte';
  import Journey from './journey/Journey.svelte';
  import Notifications from './notifications/Notifications.svelte';
  import WidgetScreen from './settings/WidgetScreen.svelte';

  let { route }: { route: GroupRoute } = $props();
</script>

{#if route.name === 'groups'}<Groups />
{:else if route.name === 'group'}<Group id={route.id} />
{:else if route.name === 'group-edit'}<GroupEdit id={route.id} />
{:else if route.name === 'group-people'}<GroupPeople id={route.id} />
{:else if route.name === 'challenge'}<Challenge groupId={route.groupId} id={route.id} />
{:else if route.name === 'challenge-new'}<ChallengeNew groupId={route.groupId} />
{:else if route.name === 'event'}<Event groupId={route.groupId} id={route.id} />
{:else if route.name === 'event-edit'}<EventEdit groupId={route.groupId} id={route.id} />
{:else if route.name === 'notifications'}<Notifications />
{:else if route.name === 'journey'}<Journey />
{:else}<WidgetScreen />
{/if}
