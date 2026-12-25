<script lang="ts">
  import { onMount } from 'svelte';

  import { t, translateKey } from './lib/i18n';
  import { call, CommandError, type Activity, type AppStatus, type IpcError } from './lib/ipc';

  let status = $state<AppStatus>();
  let activities = $state<Activity[]>();
  let error = $state<IpcError>();

  async function attempt(action: () => Promise<void>) {
    error = undefined;
    try {
      await action();
    } catch (e) {
      if (!(e instanceof CommandError)) throw e;
      error = e.detail;
    }
  }

  async function load() {
    status = await call('app_status');
    const page = await call('activity_list', { fromDate: '2000-01-01', toDate: '2100-01-01', cursor: null });
    activities = page.items;
  }

  /** Synthetic record for checking storage. */
  async function save(activeMs: number) {
    const now = Date.now();
    await call('activity_create', {
      activityType: 'OTHER',
      title: null,
      startedAtMs: now - 60_000,
      endedAtMs: now,
      utcOffsetMinutes: -new Date().getTimezoneOffset(),
      activeMs,
      distanceM: null,
      notes: null,
    });
    await load();
  }

  onMount(() => void attempt(load));

  const button = 'min-h-12 rounded-xl px-4 font-medium';
</script>

<main class="mx-auto flex min-h-dvh max-w-lg flex-col gap-6 p-5 text-base">
  <h1 class="text-3xl font-bold">FitnessCircle</h1>

  {#if error}
    <div role="alert" class="rounded-xl bg-red-100 p-4 text-red-950 dark:bg-red-950 dark:text-red-100">
      <p>{translateKey(error.messageKey)}</p>
      {#if error.retryable}
        <button class="{button} mt-2 -ml-4 underline" onclick={() => attempt(load)}>{t('app.retry')}</button>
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
  {:else if !error}
    <p role="status">{t('app.loading')}</p>
  {/if}

  {#if activities}
    <section class="flex flex-col gap-3" aria-labelledby="records">
      <h2 id="records" class="text-xl font-semibold">{t('test.title')} ({activities.length})</h2>
      <button class="{button} bg-teal-700 text-white" onclick={() => attempt(() => save(60_000))}>
        {t('test.add')}
      </button>
      <button class="{button} border border-current" onclick={() => attempt(() => save(-1))}>
        {t('test.addInvalid')}
      </button>
      <ul class="flex flex-col gap-2">
        {#each activities as activity (activity.id)}
          <li class="rounded-xl bg-neutral-100 p-3 dark:bg-neutral-800">
            {new Date(activity.startedAtMs).toLocaleString()}
            <span class="block text-sm">
              {activity.distanceM === null ? t('test.unavailable') : `${activity.distanceM} m`}
            </span>
          </li>
        {:else}
          <li>{t('test.empty')}</li>
        {/each}
      </ul>
    </section>
  {/if}
</main>
