<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { t } from '../../lib/i18n';
  import { call, watchRun, type ActiveRun, type RecoveryChoice } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';

  let { changed }: { changed: () => void } = $props();
  let run = $state.raw<ActiveRun | null>(null);
  const action = new Action();

  const open = $derived(run && !['COMPLETED', 'DISCARDED'].includes(run.state) ? run : null);

  const start = () =>
    action.run(async () => {
      run = await call('run_start', { utcOffsetMinutes: -new Date().getTimezoneOffset() });
    });

  const change = (name: 'run_pause' | 'run_resume' | 'run_finish', sessionId: string) =>
    action.run(async () => {
      run = await call(name, { sessionId });
      if (name === 'run_finish') changed();
    });

  const recover = (choice: RecoveryChoice, sessionId: string) =>
    action.run(async () => {
      run = await call('run_recover', { sessionId, choice });
      changed();
    });

  async function discard(sessionId: string) {
    const sure = await router.confirm(t('run.discard.title'), [t('run.discard.text')], t('run.discard'));
    if (sure) await recover('DISCARD', sessionId);
  }

  function time(ms: number) {
    const seconds = Math.floor(ms / 1000);
    return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
  }

  onMount(() => void action.read(() => watchRun((value) => (run = value))));
</script>

<Section title={t('run.title')}>
  <ErrorBox error={action.error} />
  {#if open}
    <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 wrap-normal">
      <dt class="text-muted">{t('run.time')}</dt>
      <dd>{time(open.activeMs)}</dd>
      <dt class="text-muted">{t('run.distance')}</dt>
      <dd>{open.distanceM === null ? t('run.unavailable') : `${(open.distanceM / 1000).toFixed(2)} km`}</dd>
      <dt class="text-muted">{t('run.points')}</dt>
      <dd>{open.savedPoints}</dd>
    </dl>
    {#if open.state === 'INTERRUPTED'}
      <p>{t('run.interrupted')}</p>
      <Button kind="primary" busy={action.busy} onclick={() => recover('RESUME', open.sessionId)}>
        {t('run.continue')}
      </Button>
      <Button busy={action.busy} onclick={() => recover('SAVE', open.sessionId)}>{t('run.save')}</Button>
      <Button busy={action.busy} onclick={() => discard(open.sessionId)}>{t('run.discard')}</Button>
    {:else}
      {#if open.state === 'RECORDING' && !open.hasSignal}
        <p role="status">{t('run.noSignal')}</p>
      {/if}
      {#if open.state === 'PAUSED'}
        <Button kind="primary" busy={action.busy} onclick={() => change('run_resume', open.sessionId)}>
          {t('run.resume')}
        </Button>
      {:else}
        <Button kind="primary" busy={action.busy} onclick={() => change('run_pause', open.sessionId)}>
          {t('run.pause')}
        </Button>
      {/if}
      <Button busy={action.busy} onclick={() => change('run_finish', open.sessionId)}>
        {t('run.finish')}
      </Button>
    {/if}
  {:else}
    <Button kind="primary" busy={action.busy} onclick={start}>{t('run.start')}</Button>
  {/if}
</Section>
