<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import { offsetAt } from '../../lib/dates';
  import { hasField } from '../../lib/errors';
  import { fitness, Source } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call, type OccurrenceRef, type PhonePage } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { run } from '../../lib/run.svelte';

  let { occurrence }: { occurrence?: OccurrenceRef | undefined } = $props();
  // Read again when the person comes back from Android's settings.
  const source = new Source(() => call('run_check'));
  const action = new Action();
  const needsSettings = $derived(
    action.error &&
      (hasField(action.error, 'location', 'blocked') || hasField(action.error, 'location', 'approximate')),
  );

  const start = () =>
    action.run(async () => {
      const request = { utcOffsetMinutes: offsetAt(Date.now()), occurrence: occurrence ?? null };
      run.tell(await call('run_start', request));
      fitness.changed();
    });
  const openPage = (page: PhonePage) =>
    action.run(async () => void (await call('phone_page_open', { page })));
</script>

<ErrorBox error={action.error} />
{#if needsSettings}
  <Button onclick={() => openPage('APP')}>{t('run.openApp')}</Button>
{/if}
<Loaded {source}>
  {#snippet children(check)}
    {#if check.problem === 'NO_GPS'}
      <p>{t('run.noGps')}</p>
      <Button kind="primary" onclick={() => void router.push({ name: 'activity-edit', id: null })}>
        {t('run.byHand')}
      </Button>
    {:else if check.problem === 'LOCATION_OFF'}
      <p role="status">{t('run.locationOff')}</p>
      <Button kind="primary" busy={action.busy} onclick={() => openPage('LOCATION')}>
        {t('run.openLocation')}
      </Button>
      <Button busy={source.busy} onclick={source.reload}>{t('run.checkAgain')}</Button>
    {:else}
      {#if check.asksPermission}<p>{t('run.why')}</p>{/if}
      {#each check.warnings as warning (warning)}
        <div class="flex flex-col gap-3 rounded-2xl border border-line bg-surface p-4">
          <p>{t(`run.warn.${warning}`)}</p>
          {#if warning !== 'SCREEN_OFF_STOPS_GPS'}
            <Button busy={action.busy} onclick={() => openPage('APP')}>{t('run.openApp')}</Button>
          {/if}
        </div>
      {/each}
      <Button kind="primary" busy={action.busy} onclick={start}>{t('run.start')}</Button>
      <Button kind="quiet" onclick={() => void router.push({ name: 'run-battery' })}>
        {t('run.battery')}
      </Button>
    {/if}
  {/snippet}
</Loaded>
