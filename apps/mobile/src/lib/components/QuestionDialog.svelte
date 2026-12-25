<script lang="ts">
  import { onMount } from 'svelte';

  import { t } from '../i18n';
  import { router, type Question } from '../router.svelte';
  import Button from './Button.svelte';

  let { question }: { question: Question } = $props();
  const id = $props.id();
  let heading: HTMLElement;

  onMount(() => heading.focus());

  function escape(event: KeyboardEvent) {
    if (event.key === 'Escape') router.answer();
  }
</script>

<svelte:window onkeydown={escape} />

<div class="fixed inset-0 z-30 flex flex-col overflow-y-auto bg-black/60">
  <!-- Touching beside the dialog closes it. TalkBack uses the cancel button or the back gesture. -->
  <button
    type="button"
    class="min-h-12 flex-1 cursor-default"
    aria-hidden="true"
    tabindex="-1"
    onclick={() => router.answer()}
  ></button>
  <div
    role="dialog"
    aria-modal="true"
    aria-labelledby={id}
    aria-describedby={question.text.length ? `${id}-text` : undefined}
    class="mx-auto flex w-full max-w-lg flex-col gap-4 rounded-t-3xl bg-surface p-5"
    style:padding-bottom="calc(1.25rem + env(safe-area-inset-bottom))"
  >
    <h2 {id} bind:this={heading} tabindex="-1" class="text-xl font-bold outline-none">{question.title}</h2>
    {#if question.text.length}
      <div id="{id}-text" class="flex flex-col gap-2">
        {#each question.text as line (line)}<p>{line}</p>{/each}
      </div>
    {/if}
    <div class="flex flex-col gap-3">
      {#each question.choices as choice (choice.value)}
        <Button kind={choice.danger ? 'danger' : 'secondary'} onclick={() => router.answer(choice.value)}>
          {choice.label}
        </Button>
      {/each}
      <Button kind="quiet" onclick={() => router.answer()}>{t('app.cancel')}</Button>
    </div>
  </div>
</div>
