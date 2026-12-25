<script lang="ts">
  import { setContext, tick, type Snippet } from 'svelte';

  import type { Action } from '../action.svelte';
  import ErrorBox from './ErrorBox.svelte';

  type Props = {
    action: Action;
    /** Fields of this form that show their own errors. */
    shown?: string[];
    errorText?: string | undefined;
    onsubmit: () => unknown;
    children: Snippet;
  };
  let { action, shown = [], errorText, onsubmit, children }: Props = $props();
  let form = $state<HTMLFormElement>();
  /** What is typed while the form is being saved would be lost when it closes. */
  setContext('form-busy', () => action.busy);

  /** TalkBack continues at the first wrong field, or at the message when no field is wrong. */
  $effect(() => {
    if (!action.error) return;
    void tick().then(() => {
      const target = form?.querySelector<HTMLElement>('[aria-invalid="true"], [data-invalid]');
      (target ?? form?.querySelector<HTMLElement>('[role="alert"]'))?.focus();
    });
  });

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void onsubmit();
  }
</script>

<form bind:this={form} class="flex flex-col gap-5" novalidate onsubmit={submit}>
  <ErrorBox error={action.error} {shown} text={errorText} />
  {@render children()}
</form>
