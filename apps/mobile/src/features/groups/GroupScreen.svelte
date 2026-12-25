<script lang="ts">
  import { untrack, type Snippet } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import IconButton from '../../lib/components/IconButton.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import SavedNote from '../../lib/components/SavedNote.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { groups } from '../../lib/groups.svelte';
  import { t } from '../../lib/i18n';
  import type { GroupDetail } from '../../lib/ipc';
  import { people } from '../../lib/people.svelte';

  type Props = {
    id: string;
    title: string;
    menu?: Snippet<[GroupDetail]>;
    /** Reads what else the screen shows. */
    refresh?: () => unknown;
    /** `online`: the group was read from the server, so changes can be offered. */
    children: Snippet<[group: GroupDetail, online: boolean]>;
  };
  /** One group or a part of it. All these screens show the same state. */
  let { id, title, menu, refresh, children }: Props = $props();

  const loading = new Action();
  const view = $derived(groups.get(id));
  const online = $derived(view?.savedAtMs === null);
  const load = () => loading.readLast(() => groups.load(id));

  /** Again after a block or another change between people, which decides who is in the group and who is shown. */
  $effect(() => {
    void people.version;
    untrack(() => void load());
  });
</script>

<Screen {title}>
  {#snippet actions()}
    {#if !groups.isGone(id)}
      <IconButton
        icon="refresh"
        label={t('app.refresh')}
        busy={loading.busy}
        onclick={() => {
          void load();
          void refresh?.();
        }}
      />
    {/if}
    {#if view && online && !groups.isGone(id)}{@render menu?.(view.group)}{/if}
  {/snippet}
  {#if groups.isGone(id)}
    <p role="alert">{t('group.gone')}</p>
  {:else}
    <ErrorBox error={loading.error} retry={load} busy={loading.busy} />
    {#if view}
      {#if !online}
        <SavedNote savedAtMs={view.savedAtMs} />
        <p class="font-semibold">{t('app.needsConnection')}</p>
      {/if}
      {@render children(view.group, online)}
    {:else if loading.busy}
      <Loading />
    {/if}
  {/if}
</Screen>
