<script lang="ts">
  import { onMount } from 'svelte';

  import type { Attempt } from '../lib/attempt';
  import { t } from '../lib/i18n';
  import { call, watchRun, type ActiveRun, type RecoveryChoice } from '../lib/ipc';
  import { primaryButton, secondaryButton } from '../lib/ui';

  let { attempt, changed }: { attempt: Attempt; changed: () => void } = $props();
  let run = $state<ActiveRun | null>(null);

  const open = $derived(run && !['COMPLETED', 'DISCARDED'].includes(run.state) ? run : null);

  const start = () =>
    attempt(async () => {
      run = await call('run_start', { utcOffsetMinutes: -new Date().getTimezoneOffset() });
    });

  const change = (name: 'run_pause' | 'run_resume' | 'run_finish', sessionId: string) =>
    attempt(async () => {
      run = await call(name, { sessionId });
      if (name === 'run_finish') changed();
    });

  const recover = (choice: RecoveryChoice, sessionId: string) =>
    attempt(async () => {
      run = await call('run_recover', { sessionId, choice });
      changed();
    });

  function time(ms: number) {
    const seconds = Math.floor(ms / 1000);
    return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
  }

  onMount(() => void attempt(() => watchRun((value) => (run = value))));
</script>

<section class="flex flex-col gap-3" aria-labelledby="run">
  <h2 id="run" class="text-xl font-semibold">{t('run.title')}</h2>
  {#if open}
    <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
      <dt>{t('run.time')}</dt>
      <dd>{time(open.activeMs)}</dd>
      <dt>{t('run.distance')}</dt>
      <dd>{open.distanceM === null ? t('run.unavailable') : `${(open.distanceM / 1000).toFixed(2)} km`}</dd>
      <dt>{t('run.points')}</dt>
      <dd>{open.savedPoints}</dd>
    </dl>
    {#if open.state === 'INTERRUPTED'}
      <p>{t('run.interrupted')}</p>
      <button class={primaryButton} onclick={() => recover('RESUME', open.sessionId)}>
        {t('run.continue')}
      </button>
      <button class={secondaryButton} onclick={() => recover('SAVE', open.sessionId)}>{t('run.save')}</button>
      <button class={secondaryButton} onclick={() => recover('DISCARD', open.sessionId)}>
        {t('run.discard')}
      </button>
    {:else}
      {#if open.state === 'RECORDING' && !open.hasSignal}
        <p role="status">{t('run.noSignal')}</p>
      {/if}
      {#if open.state === 'PAUSED'}
        <button class={primaryButton} onclick={() => change('run_resume', open.sessionId)}>
          {t('run.resume')}
        </button>
      {:else}
        <button class={primaryButton} onclick={() => change('run_pause', open.sessionId)}>
          {t('run.pause')}
        </button>
      {/if}
      <button class={secondaryButton} onclick={() => change('run_finish', open.sessionId)}>
        {t('run.finish')}
      </button>
    {/if}
  {:else}
    <button class={primaryButton} onclick={start}>{t('run.start')}</button>
  {/if}
</section>
