<script lang="ts" generics="T">
  import { t } from '../i18n';
  import type { Pager } from '../pager.svelte';
  import Button from './Button.svelte';
  import ErrorBox from './ErrorBox.svelte';
  import Loading from './Loading.svelte';

  let { pager }: { pager: Pager<T> } = $props();

  /** The next page is read shortly before the end is on screen. The button does the same for everyone else. */
  function whenNear(node: HTMLElement) {
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((item) => item.isIntersecting) && !pager.error) void pager.next();
      },
      { rootMargin: '600px' },
    );
    observer.observe(node);
    return () => observer.disconnect();
  }
</script>

{#if pager.stale && pager.items.length}<p role="status" class="text-muted">{t('app.stale')}</p>{/if}
<ErrorBox error={pager.error} retry={pager.retry} busy={pager.busy} />
{#if !pager.loaded && pager.busy}
  <Loading />
{:else if pager.cursor && !pager.error}
  {#key pager.cursor}
    <div {@attach whenNear}><Button busy={pager.busy} onclick={pager.next}>{t('app.more')}</Button></div>
  {/key}
{/if}
