<script lang="ts">
  import { onMount } from 'svelte';

  import Health from './features/Health.svelte';
  import Records from './features/Records.svelte';
  import Run from './features/Run.svelte';
  import { createAttempt } from './lib/attempt';
  import { t, translateKey } from './lib/i18n';
  import { call, type AppStatus, type IpcError } from './lib/ipc';
  import { secondaryButton } from './lib/ui';

  let status = $state<AppStatus>();
  let error = $state<IpcError>();
  let records = $state<Records>();

  const attempt = createAttempt((value) => (error = value));

  async function load() {
    status = await call('app_status');
  }

  const changed = () => void attempt(async () => records?.load());

  onMount(() => void attempt(load));
</script>

<main class="mx-auto flex min-h-dvh max-w-lg flex-col gap-6 p-5 text-base">
  <h1 class="text-3xl font-bold">FitnessCircle</h1>

  {#if error}
    <div role="alert" class="rounded-xl bg-red-100 p-4 text-red-950 dark:bg-red-950 dark:text-red-100">
      <p>{translateKey(error.messageKey)}</p>
      {#if error.retryable && !status}
        <button class="{secondaryButton} mt-3" onclick={() => attempt(load)}>{t('app.retry')}</button>
      {/if}
    </div>
  {/if}

  {#if status}
    <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
      <dt>{t('app.version')}</dt>
      <dd>{status.appVersion}</dd>
      <dt>{t('app.database')}</dt>
      <dd>{status.schemaVersion}</dd>
    </dl>
    <Run {attempt} {changed} />
    <Health {attempt} {changed} />
    <Records {attempt} bind:this={records} />
  {:else if !error}
    <p role="status">{t('app.loading')}</p>
  {/if}
</main>
