<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from './lib/action.svelte';
  import ErrorBox from './lib/components/ErrorBox.svelte';
  import Loading from './lib/components/Loading.svelte';
  import { watchApp, type AppEvent } from './lib/ipc';
  import { fitness } from './lib/fitness.svelte';
  import { health } from './lib/health.svelte';
  import { t } from './lib/i18n';
  import { notice } from './lib/notice.svelte';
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
    else if (event === 'PLAN_CHANGED') fitness.changed();
    else if (event === 'APP_STOPPED') notice.show(t('problems.notice'), toProblems());
    else void session.follow(event);
  }

  const toProblems = () => ({
    label: t('problems.show'),
    run: () => void router.push({ name: 'problems' }),
  });

  /** The clocks and the day may be different when the app comes back to the front. */
  function seen() {
    if (document.visibilityState !== 'visible') return;
    fitness.changed();
    void health.automatic();
  }

  onMount(() => {
    router.start();
    void load();
    return () => router.stop();
  });
</script>

<svelte:document onvisibilitychange={seen} />

{#if session.status}
  {#key session.status.session}<Shell state={session.status.session} />{/key}
{:else}
  <main class="mx-auto flex min-h-dvh max-w-lg flex-col justify-center gap-6 p-5">
    <h1 class="text-3xl font-bold">Fitness<wbr />Circle</h1>
    <ErrorBox error={starting.error} retry={load} busy={starting.busy} />
    {#if !starting.error}<Loading />{/if}
  </main>
{/if}
