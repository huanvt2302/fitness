<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from './lib/action.svelte';
  import ErrorBox from './lib/components/ErrorBox.svelte';
  import Loading from './lib/components/Loading.svelte';
  import { watchApp, type AppEvent } from './lib/ipc';
  import { posts } from './lib/posts.svelte';
  import { router } from './lib/router.svelte';
  import { session } from './lib/session.svelte';
  import Shell from './Shell.svelte';

  const starting = new Action();
  const load = () =>
    starting.read(async () => {
      // First, so that no change is missed between the two.
      await watchApp(changed);
      await session.load();
    });

  function changed(event: AppEvent) {
    if (event === 'POSTS_CHANGED') posts.pendingChanged();
    else void session.follow(event);
  }

  onMount(() => {
    router.start();
    void load();
    return () => router.stop();
  });
</script>

{#if session.status}
  {#key session.status.session}<Shell state={session.status.session} />{/key}
{:else}
  <main class="mx-auto flex min-h-dvh max-w-lg flex-col justify-center gap-6 p-5">
    <h1 class="text-3xl font-bold">Fitness<wbr />Circle</h1>
    <ErrorBox error={starting.error} retry={load} busy={starting.busy} />
    {#if !starting.error}<Loading />{/if}
  </main>
{/if}
