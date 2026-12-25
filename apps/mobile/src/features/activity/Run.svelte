<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import { fitness } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call, type RecoveryChoice } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { run } from '../../lib/run.svelte';
  import { clock } from '../../lib/values';

  const action = new Action();

  const open = $derived(run.open);

  const start = () =>
    action.run(async () => {
      run.current = await call('run_start', { utcOffsetMinutes: -new Date().getTimezoneOffset() });
    });

  const change = (name: 'run_pause' | 'run_resume' | 'run_finish', sessionId: string) =>
    action.run(async () => {
      run.current = await call(name, { sessionId });
      if (name === 'run_finish') fitness.changed();
    });

  const recover = (choice: RecoveryChoice, sessionId: string) =>
    action.run(async () => {
      run.current = await call('run_recover', { sessionId, choice });
      fitness.changed();
    });

  async function discard(sessionId: string) {
    const sure = await router.confirm(t('run.discard.title'), [t('run.discard.text')], t('run.discard'));
    if (sure) await recover('DISCARD', sessionId);
  }

  onMount(() => void action.read(() => run.watch()));
</script>

<ErrorBox error={action.error} />
{#if open}
  <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 wrap-normal">
    <dt class="text-muted">{t('run.time')}</dt>
    <dd>{clock(open.activeMs)}</dd>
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
