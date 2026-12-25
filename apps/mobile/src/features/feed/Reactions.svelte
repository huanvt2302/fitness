<script lang="ts">
  import type { Action } from '../../lib/action.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import { t } from '../../lib/i18n';
  import { call, type Post, type ReactionKind } from '../../lib/ipc';
  import { posts } from '../../lib/posts.svelte';

  let { post, action }: { post: Post; action: Action } = $props();

  const kinds: ReactionKind[] = ['CHEER', 'STRONG', 'FIRE', 'HEART'];
  /** The last choice while requests are running. */
  let wanted = $state<ReactionKind | null>();
  const saved = $derived(posts.isUnsure(post.id) ? undefined : post.myReaction);
  const chosen = $derived(wanted === undefined ? saved : wanted);
  const count = (kind: ReactionKind) => post.reactions.find((item) => item.kind === kind)?.count ?? 0;

  /** One request at a time. Quick taps end with the last choice. */
  async function choose(kind: ReactionKind) {
    wanted = chosen === kind ? null : kind;
    if (action.busy) return;
    await action.run(async () => {
      let sent: ReactionKind | null | undefined;
      while (wanted !== undefined && sent !== wanted) {
        sent = wanted;
        await posts.change(post.id, call('reaction_set', { postId: post.id, kind: sent }));
      }
    });
    wanted = undefined;
  }
</script>

<div role="group" aria-label={t('reaction.label')} class="flex flex-wrap gap-2">
  {#each kinds as kind (kind)}
    {const mine = $derived(chosen === kind)}
    <button
      type="button"
      aria-pressed={mine}
      aria-label="{t(`reaction.${kind}`)}, {count(kind)}"
      title={t(`reaction.${kind}`)}
      class="flex min-h-12 min-w-14 shrink-0 grow items-center justify-center gap-1.5 rounded-full px-2 {mine
        ? 'border-2 border-accent bg-accent-soft font-bold text-accent-ink'
        : 'border border-control text-muted'}"
      onclick={() => void choose(kind)}
    >
      <Icon name={kind} size={22} filled={mine && kind !== 'STRONG'} />
      {#if count(kind)}<span>{count(kind)}</span>{/if}
    </button>
  {/each}
</div>
