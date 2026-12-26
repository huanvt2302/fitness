<script lang="ts">
  import { t } from '../i18n';
  import { notice } from '../notice.svelte';
  import Button from './Button.svelte';
  import IconButton from './IconButton.svelte';

  const content = $derived(notice.content);

  function next() {
    content?.next?.run();
    notice.clear();
  }
</script>

<!-- The live region is always present, because TalkBack announces only changes inside it. -->
<div class="mx-auto w-[calc(100%-2rem)] max-w-md">
  <div role="status">
    {#if content}
      <div
        class="mb-2 flex flex-wrap items-center gap-x-2 rounded-tile bg-surface py-1 pr-1 pl-5 shadow-float animate-float"
      >
        <p class="min-w-0 flex-1 basis-40 py-2">{content.text}</p>
        {#if content.next}<Button kind="quiet" onclick={next}>{content.next.label}</Button>{/if}
        <IconButton icon="close" label={t('app.close')} onclick={notice.clear} />
      </div>
    {/if}
  </div>
</div>
