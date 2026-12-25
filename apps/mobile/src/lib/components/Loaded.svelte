<script lang="ts" generics="T">
  import type { Snippet } from 'svelte';

  import type { Source } from '../fitness.svelte';
  import { t } from '../i18n';
  import ErrorBox from './ErrorBox.svelte';
  import Loading from './Loading.svelte';

  /** What was read before stays visible after an error. */
  let { source, children }: { source: Source<T>; children: Snippet<[NonNullable<T>]> } = $props();
</script>

<ErrorBox error={source.error} retry={source.reload} busy={source.busy} />
{#if source.value !== undefined && source.value !== null}
  {#if source.error}<p role="status" class="text-muted">{t('app.stale')}</p>{/if}
  {@render children(source.value)}
{:else if source.busy}
  <Loading />
{/if}
