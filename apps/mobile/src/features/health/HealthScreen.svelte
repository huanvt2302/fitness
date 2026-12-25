<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { fitness, Source } from '../../lib/fitness.svelte';
  import { health } from '../../lib/health.svelte';
  import { formatTime, t } from '../../lib/i18n';
  import { call, type HealthDataType, type HealthStatus, type SyncResult } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import Sources from './Sources.svelte';
  import Steps from './Steps.svelte';

  const TYPES: HealthDataType[] = ['EXERCISE', 'DISTANCE', 'HEART_RATE', 'STEPS'];

  const source = new Source(() => call('health_status'));
  const action = new Action();
  let refused = $state(false);
  let result = $state.raw<SyncResult | null>(null);

  const busy = $derived(action.busy || health.importing);

  async function read() {
    result = null;
    try {
      result = await health.import();
    } catch (error) {
      // The screen also tells that the last import did not finish.
      fitness.changed();
      throw error;
    }
  }

  const allow = () =>
    action.run(async () => {
      const status = await health.allow(TYPES);
      source.value = status;
      refused = status.link !== 'CONNECTED';
      if (!refused) await read();
    });
  const open = () => action.run(async () => void (await call('health_open')));

  async function disconnect(status: HealthStatus) {
    const choices = [{ value: 'keep', label: t('health.keep') }];
    if (hasData(status)) choices.push({ value: 'delete', label: t('health.delete') });
    const text = [t('health.disconnect.text')];
    const choice = await router.ask({ title: t('health.disconnect.title'), text, choices });
    if (choice === 'delete') await remove(status);
    else if (choice) await leave(false);
  }

  async function remove({ importedSessions }: HealthStatus) {
    const text = [t('health.delete.text', { sessions: importedSessions })];
    if (await router.confirm(t('health.delete.title'), text, t('health.delete'))) await leave(true);
  }

  const leave = (deleteImported: boolean) =>
    action.run(async () => {
      result = null;
      source.value = await call('health_disconnect', { deleteImported });
      fitness.changed();
    });

  const hasData = (status: HealthStatus) => status.importedSessions > 0 || status.importedStepDays > 0;
  const has = (status: HealthStatus, ...types: HealthDataType[]) =>
    types.some((type) => status.granted.includes(type));
</script>

<Screen title={t('health.title')}>
  <ErrorBox error={action.error} />
  <Loaded {source}>
    {#snippet children(status)}
      {#if status.availability !== 'AVAILABLE'}
        <p>{t(`health.${status.availability}`)}</p>
        {#if status.availability === 'UPDATE_REQUIRED'}
          <Button kind="primary" {busy} onclick={open}>{t('health.get')}</Button>
        {/if}
      {:else if status.link === 'NOT_CONNECTED'}
        <p>{t('health.intro')}</p>
        <ul class="flex list-disc flex-col gap-1 pl-5">
          {#each TYPES as type (type)}<li>{t(`health.purpose.${type}`)}</li>{/each}
        </ul>
        <p>{t('health.watch')}</p>
        <p class="text-muted">{t('health.when')}</p>
        {#if refused}<p role="status">{t('health.nothing')}</p>{/if}
        <Button kind="primary" {busy} onclick={allow}>{t('health.connect')}</Button>
        {#if refused}<Button {busy} onclick={open}>{t('health.open')}</Button>{/if}
      {:else if status.link === 'NEEDS_PERMISSION'}
        <p role="status">{t('health.NEEDS_PERMISSION')}</p>
        <Button kind="primary" {busy} onclick={allow}>{t('health.again')}</Button>
        <Button {busy} onclick={open}>{t('health.open')}</Button>
      {/if}
      {#if !has(status, 'EXERCISE') && has(status, 'DISTANCE', 'HEART_RATE')}
        <p role="status">{t('health.needsExercise')}</p>
      {/if}
      {#if status.availability === 'AVAILABLE' && status.link === 'CONNECTED'}
        <div class="flex flex-col gap-1">
          <p>
            {status.lastSyncMs === null
              ? t('health.never')
              : t('health.last', { time: formatTime(status.lastSyncMs) })}
          </p>
          <div role="status">
            {#if health.importing}
              <p>{t('health.syncing')}</p>
            {:else if status.lastSyncFailed}
              <p>{t('health.failed')}</p>
            {:else if result}
              <p>{t('health.result', result)}</p>
              {#if result.skipped}<p>{t('health.skipped', result)}</p>{/if}
            {/if}
          </div>
        </div>
        <Button kind="primary" {busy} onclick={() => action.run(read)}>{t('health.sync')}</Button>
        <p class="text-sm text-muted">{t('health.when')}</p>
        <Section title={t('health.types')}>
          <dl class="grid grid-cols-[1fr_auto] gap-x-4 gap-y-2 rounded-2xl border border-line bg-surface p-4">
            {#each TYPES as type (type)}
              <dt>{t(`health.${type}`)}</dt>
              <dd class="text-muted">{t(has(status, type) ? 'health.on' : 'health.off')}</dd>
            {/each}
          </dl>
          {#if !TYPES.every((type) => has(status, type))}
            <Button {busy} onclick={allow}>{t('health.more')}</Button>
          {/if}
          <Button {busy} onclick={open}>{t('health.open')}</Button>
        </Section>
        <Sources sources={status.sources} />
        {#if has(status, 'STEPS')}<Steps />{/if}
      {/if}
      {#if status.link !== 'NOT_CONNECTED'}
        <Button {busy} onclick={() => disconnect(status)}>{t('health.disconnect')}</Button>
      {/if}
      {#if hasData(status)}
        <Button kind="quiet" {busy} onclick={() => remove(status)}>{t('health.delete')}</Button>
      {/if}
    {/snippet}
  </Loaded>
</Screen>
