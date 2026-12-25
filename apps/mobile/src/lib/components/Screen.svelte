<script lang="ts">
  import { onMount, type Snippet } from 'svelte';

  import { t } from '../i18n';
  import { router } from '../router.svelte';
  import IconButton from './IconButton.svelte';

  type Props = {
    title: string;
    /** The first screen and the tabs have no back button. */
    back?: boolean;
    actions?: Snippet;
    children: Snippet;
  };
  let { title, back = true, actions, children }: Props = $props();
  let heading: HTMLElement;

  /** TalkBack continues at the title of the screen that has just opened. */
  onMount(() => {
    window.scrollTo(0, 0);
    heading.focus({ preventScroll: true });
  });
</script>

<main class="mx-auto flex w-full max-w-lg flex-col gap-5 px-4 pb-8">
  <header class="flex items-center gap-1 pt-3">
    {#if back}
      <span class="-ml-3">
        <IconButton icon="back" label={t('app.back')} onclick={() => void router.back()} />
      </span>
    {/if}
    <h1
      bind:this={heading}
      tabindex="-1"
      class="min-w-0 flex-1 text-2xl font-bold tracking-tight outline-none"
    >
      {title}
    </h1>
    {@render actions?.()}
  </header>
  {@render children()}
</main>
