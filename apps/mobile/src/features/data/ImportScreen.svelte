<script lang="ts">
  import { onDestroy } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { fitness } from '../../lib/fitness.svelte';
  import { formatTime, t } from '../../lib/i18n';
  import { call, type DataCounts, type ImportPreview } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { isEmpty } from './counts';
  import Counts from './Counts.svelte';

  const action = new Action();
  let preview = $state.raw<ImportPreview>();
  let added = $state.raw<DataCounts>();

  onDestroy(() => void call('data_transfer_cancel'));

  const choose = () =>
    action.run(async () => {
      // Nothing: the person closed the dialog, so the screen stays as it is.
      preview = (await call('data_import_open')) ?? preview;
    });

  async function add() {
    const done = await action.run(async () => {
      added = await call('data_import_apply');
      fitness.changed();
    });
    // What was read is used up, whatever happened.
    if (!done) preview = undefined;
  }
</script>

<Screen title={t('import.title')}>
  <ErrorBox error={action.error} />
  {#if added}
    <p role="status" class="font-semibold">
      {t('import.done', { activities: added.activities, plans: added.plans })}
    </p>
    <Section title={t('import.added')}><Counts counts={added} /></Section>
    <Button kind="primary" onclick={() => router.back()}>{t('app.close')}</Button>
  {:else if preview}
    <p role="status">
      {t('import.from', { date: formatTime(preview.createdAtMs) })} · {t('app.version')}
      {preview.appVersion}
    </p>
    {#if !preview.sameAccount}
      <p class="rounded-tile bg-danger-soft p-4 text-danger-ink font-semibold">{t('import.otherAccount')}</p>
    {/if}
    <Section title={t('import.inFile')}>
      {#if isEmpty(preview.inFile)}<p>{t('data.empty')}</p>{:else}<Counts counts={preview.inFile} />{/if}
    </Section>
    {#if isEmpty(preview.toAdd)}
      <p>{t('import.nothing')}</p>
    {:else}
      <Section title={t('import.toAdd')}><Counts counts={preview.toAdd} /></Section>
      <p>{t('import.deletedReturn')}</p>
      <p role="status">{action.busy ? t('import.working') : ''}</p>
      <Button kind="primary" busy={action.busy} onclick={add}>{t('import.add')}</Button>
    {/if}
    <Button busy={action.busy} onclick={choose}>{t('import.choose')}</Button>
  {:else}
    <p>{t('import.what')}</p>
    <p>{t('import.noSocial')}</p>
    <p role="status">{action.busy ? t('import.reading') : ''}</p>
    <Button kind="primary" busy={action.busy} onclick={choose}>{t('import.choose')}</Button>
  {/if}
</Screen>
