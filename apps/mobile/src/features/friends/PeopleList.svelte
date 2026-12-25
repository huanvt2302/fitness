<script lang="ts">
  import { untrack, type Snippet } from 'svelte';

  import PagerEnd from '../../lib/components/PagerEnd.svelte';
  import { call, type PeopleFilter, type Person } from '../../lib/ipc';
  import { Pager } from '../../lib/pager.svelte';
  import { people } from '../../lib/people.svelte';
  import PersonRow from './PersonRow.svelte';

  type Props = {
    filter: PeopleFilter;
    empty: Snippet;
    actions?: Snippet<[Person]>;
    /** People who are not shown, by ID. */
    without?: string[];
  };
  let { filter, empty, actions, without = [] }: Props = $props();

  const pager = new Pager<Person>(
    (cursor) => call('friends_list', { filter, cursor }),
    (person) => person.user.id,
  );

  const shown = $derived(pager.items.filter(({ user }) => !without.includes(user.id)));

  $effect(() => {
    void people.version;
    untrack(() => void pager.reload());
  });
</script>

{#if shown.length}
  <ul class="overflow-hidden rounded-2xl border border-line bg-surface" aria-busy={pager.busy}>
    {#each shown as person (person.user.id)}
      {#snippet own()}{@render actions?.(person)}{/snippet}
      <PersonRow {person} plain={filter === 'BLOCKED'} actions={actions && own} />
    {/each}
  </ul>
{:else if pager.loaded && !pager.cursor}
  {@render empty()}
{/if}
<PagerEnd {pager} />
