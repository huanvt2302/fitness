<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import { fitness } from '../../lib/fitness.svelte';
  import { hasField } from '../../lib/errors';
  import { t } from '../../lib/i18n';
  import { call, type ActiveRun, type PhonePage } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { run } from '../../lib/run.svelte';
  import { pace } from '../../lib/values';
  import Number from './Number.svelte';
  import RunTime from './RunTime.svelte';
  import { shortKilometres, stateText } from './texts';

  let { open }: { open: ActiveRun } = $props();
  const action = new Action();
  let locationOff = $state(false);
  const recording = $derived(open.state === 'RECORDING');
  const quiet = $derived(recording && !open.hasSignal);
  const needsSettings = $derived(
    action.error &&
      (hasField(action.error, 'location', 'blocked') || hasField(action.error, 'location', 'approximate')),
  );

  /** Asked once each time the signal is lost, and again when the person comes back. */
  $effect(() => {
    void fitness.version;
    if (!quiet) {
      locationOff = false;
      return;
    }
    // Only says why. Without an answer the general text stays.
    call('run_check').then(
      (check) => (locationOff = check.problem === 'LOCATION_OFF'),
      () => {},
    );
  });

  const change = (name: 'run_pause' | 'run_resume' | 'run_finish' | 'run_discard') =>
    action.run(async () => run.tell(await call(name, { sessionId: open.sessionId })));

  async function finish() {
    const choices = [
      { value: 'save', label: t('run.finish.save') },
      { value: 'discard', label: t('run.discard') },
    ];
    const chosen = await router.ask({ title: t('run.finish.title'), text: [], choices });
    if (chosen === 'save') await change('run_finish');
    if (chosen === 'discard') await discard();
  }

  async function discard() {
    const sure = await router.confirm(t('run.discard.title'), [t('run.discard.text')], t('run.discard'));
    if (sure) await change('run_discard');
  }

  const openPage = (page: PhonePage) =>
    action.run(async () => void (await call('phone_page_open', { page })));
</script>

<ErrorBox error={action.error} />
{#if needsSettings}
  <Button onclick={() => openPage('APP')}>{t('run.openApp')}</Button>
{/if}
<p role="status" class="text-lg font-semibold">{stateText(open)}</p>
{#if open.state === 'INTERRUPTED'}<p>{t('run.interrupted.why')}</p>{/if}
<!-- Running numbers are not announced. -->
<dl class="grid grid-cols-[repeat(auto-fit,minmax(min(100%,8rem),1fr))] gap-x-4 gap-y-6 glow p-5">
  <div>
    <dt class="text-sm text-muted">{t('run.time')}</dt>
    <dd class="metric"><RunTime /></dd>
  </div>
  <Number label={t('run.distance')} value={shortKilometres(open.distanceM)} large />
  {#if recording}
    <Number
      label={t('run.pace.now')}
      value={open.currentPaceSPerKm === null ? null : pace(open.currentPaceSPerKm)}
    />
  {/if}
  <Number label={t('run.pace.average')} value={open.paceSPerKm === null ? null : pace(open.paceSPerKm)} />
  {#if open.lastSplit && open.state !== 'INTERRUPTED'}
    <Number
      label={t('run.split.last')}
      value={open.lastSplit.paceSPerKm === null ? null : pace(open.lastSplit.paceSPerKm)}
    />
  {/if}
</dl>
{#if quiet}
  <p role="status">{locationOff ? t('run.locationOff') : t('run.noSignal')}</p>
  {#if locationOff}
    <Button busy={action.busy} onclick={() => openPage('LOCATION')}>{t('run.openLocation')}</Button>
  {/if}
{/if}
{#if open.state === 'INTERRUPTED'}
  <p>{t('run.interrupted')}</p>
  <Button kind="primary" busy={action.busy} onclick={() => change('run_resume')}>{t('run.continue')}</Button>
  <Button busy={action.busy} onclick={() => change('run_finish')}>{t('run.save')}</Button>
  <Button busy={action.busy} onclick={discard}>{t('run.discard')}</Button>
  <Button kind="quiet" onclick={() => void router.push({ name: 'run-battery' })}>{t('run.battery')}</Button>
{:else}
  {#if recording}
    <Button kind="primary" busy={action.busy} onclick={() => change('run_pause')}>{t('run.pause')}</Button>
  {:else}
    <Button kind="primary" busy={action.busy} onclick={() => change('run_resume')}>{t('run.resume')}</Button>
  {/if}
  <Button busy={action.busy} onclick={finish}>{t('run.finish')}</Button>
{/if}
