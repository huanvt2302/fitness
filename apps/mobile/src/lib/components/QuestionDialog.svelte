<script lang="ts">
  import { onMount } from 'svelte';
  import { fade, fly } from 'svelte/transition';

  import { t } from '../i18n';
  import { moves } from '../motion';
  import { router, type Question } from '../router.svelte';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';

  let { question }: { question: Question } = $props();
  const id = $props.id();
  let heading: HTMLElement;

  onMount(() => heading.focus());

  /** The sheet follows the finger down, and closes when it was pulled far enough. */
  const FAR_PX = 80;
  let from = $state<number>();
  let pulled = $state(0);

  function grab(event: PointerEvent & { currentTarget: HTMLElement }) {
    from = event.clientY;
    event.currentTarget.setPointerCapture(event.pointerId);
  }

  function pull(event: PointerEvent) {
    if (from !== undefined) pulled = Math.max(event.clientY - from, 0);
  }

  function release() {
    from = undefined;
    if (pulled > FAR_PX) router.answer();
    else pulled = 0;
  }

  function dropBack() {
    pulled = 0;
    release();
  }

  function escape(event: KeyboardEvent) {
    if (event.key === 'Escape') router.answer();
  }
</script>

<svelte:window onkeydown={escape} />

<div class="fixed inset-0 z-30 flex flex-col overflow-y-auto bg-black/50" transition:fade={moves(200)}>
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
    class="mx-auto flex w-full max-w-lg flex-col gap-4 rounded-t-[1.75rem] bg-surface px-5 shadow-float {from ===
    undefined
      ? 'transition-transform duration-200'
      : ''}"
    style:transform={pulled ? `translateY(${pulled}px)` : undefined}
    transition:fly={{ ...moves(280), y: 320 }}
    style:padding-bottom="calc(1.25rem + env(safe-area-inset-bottom))"
  >
    <!-- Only for the finger: the cancel button and the back gesture do the same. -->
    <div
      class="-mb-4 flex h-8 cursor-grab touch-none items-center justify-center"
      aria-hidden="true"
      onpointerdown={grab}
      onpointermove={pull}
      onpointerup={release}
      onpointercancel={dropBack}
    >
      <span class="h-1.5 w-10 rounded-full bg-control/50"></span>
    </div>
    <h2 {id} bind:this={heading} tabindex="-1" class="text-xl font-bold outline-none">{question.title}</h2>
    {#if question.text.length}
      <div id="{id}-text" class="flex flex-col gap-2">
        {#each question.text as line (line)}<p>{line}</p>{/each}
      </div>
    {/if}
    <div class="flex flex-col gap-3">
      {#each question.choices as choice (choice.value)}
        {#if choice.chosen !== undefined}
          <button
            type="button"
            aria-pressed={choice.chosen}
            aria-label={choice.label}
            aria-describedby={choice.hint ? `${id}-${choice.value}` : undefined}
            class="flex min-h-14 press items-center gap-3 rounded-tile px-4 py-2 text-left {choice.chosen
              ? 'bg-accent-soft text-accent-ink'
              : 'bg-soft'}"
            onclick={() => router.answer(choice.value)}
          >
            <span class="min-w-0 flex-1">
              <span class="block font-semibold">{choice.label}</span>
              {#if choice.hint}<span id="{id}-{choice.value}" class="block text-sm">{choice.hint}</span>{/if}
            </span>
            {#if choice.chosen}<Icon name="done" />{/if}
          </button>
        {:else}<Button
            kind={choice.danger ? 'danger' : 'secondary'}
            onclick={() => router.answer(choice.value)}
          >
            {choice.label}
          </Button>{/if}
      {/each}
      <Button kind="quiet" onclick={() => router.answer()}>{t('app.cancel')}</Button>
    </div>
  </div>
</div>
