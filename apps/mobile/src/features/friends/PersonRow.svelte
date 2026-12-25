<script lang="ts">
  import type { Snippet } from 'svelte';

  import Avatar from '../../lib/components/Avatar.svelte';
  import IconButton from '../../lib/components/IconButton.svelte';
  import { t } from '../../lib/i18n';
  import type { Person } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';

  type Props = {
    person: Person;
    /** Blocked people are shown without a picture and cannot be opened. */
    plain?: boolean;
    actions?: Snippet | undefined;
    note?: string | undefined;
    /** Opens more actions, named by `label`. */
    menu?: { label: string; busy: boolean; open: () => void } | undefined;
  };
  let { person, plain = false, actions, note, menu }: Props = $props();
  const user = $derived(plain ? { ...person.user, avatarVersion: null } : person.user);
</script>

{#snippet identity()}
  <Avatar {user} />
  <span class="min-w-0 flex-1">
    <span class="block font-bold">{user.displayName}</span>
    <span class="block text-sm text-muted">@{user.username}</span>
    <span class="block text-sm text-muted">{t(`relationship.${person.relationship.kind}`)}</span>
    {#if note}<span class="block text-sm font-semibold">{note}</span>{/if}
  </span>
{/snippet}

<li class="flex flex-col gap-2 border-b border-line p-3 last:border-b-0">
  {#if plain}
    <div class="flex items-center gap-3">{@render identity()}</div>
  {:else}
    <div class="flex items-center">
      <button
        type="button"
        class="flex min-h-12 min-w-0 flex-1 items-center gap-3 text-left"
        onclick={() => router.push({ name: 'person', id: user.id })}
      >
        {@render identity()}
      </button>
      {#if menu}<IconButton icon="more" label={menu.label} busy={menu.busy} onclick={menu.open} />{/if}
    </div>
  {/if}
  {#if actions}<div class="flex flex-wrap gap-2 *:flex-auto">{@render actions()}</div>{/if}
</li>
