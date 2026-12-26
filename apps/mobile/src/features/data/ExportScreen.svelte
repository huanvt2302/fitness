<script lang="ts">
  import { onDestroy } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Checkbox from '../../lib/components/Checkbox.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { hasField } from '../../lib/errors';
  import { fitness } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call, type ExportReady } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { megabytes } from '../../lib/values';
  import Counts from './Counts.svelte';

  const action = new Action();
  let withSocial = $state(false);
  let ready = $state.raw<ExportReady>();
  let saved = $state(false);
  let cancelled = $state(false);

  // A file that nobody can save any more must not stay on the phone.
  onDestroy(() => void call('data_transfer_cancel'));

  async function prepare() {
    cancelled = false;
    await action.run(async () => {
      const file = await call('data_export_prepare', { withSocial });
      if (!cancelled) ready = file;
    });
  }

  async function save() {
    await action.run(async () => {
      saved = await call('data_export_save');
      // The overview shows when a file was last saved.
      if (saved) fitness.changed();
    });
    if (action.error && hasField(action.error, 'transfer', 'gone')) ready = undefined;
  }

  async function cancel() {
    cancelled = true;
    ready = undefined;
    await call('data_transfer_cancel');
  }
</script>

<Screen title={t('export.title')}>
  <ErrorBox error={cancelled ? undefined : action.error} />
  {#if saved}
    <p role="status" class="text-lg font-semibold">{t('export.saved')}</p>
    <p>{t('export.copyIt')}</p>
    <p>{t('export.warning')}</p>
    <Button kind="primary" onclick={() => router.back()}>{t('app.close')}</Button>
  {:else if ready}
    <p role="status" class="text-lg font-semibold">{t('export.ready', { size: megabytes(ready.bytes) })}</p>
    <Counts counts={ready.counts} />
    <p>{t(`export.social.${ready.social}`, { posts: ready.posts })}</p>
    {#if ready.openLeftOut}<p>{t('export.openLeftOut')}</p>{/if}
    {#if ready.leftOut}<p>{t('export.leftOut', { count: ready.leftOut })}</p>{/if}
    <p class="rounded-tile bg-danger-soft p-4 text-danger-ink">{t('export.warning')}</p>
    <Button kind="primary" busy={action.busy} onclick={save}>{t('export.choosePlace')}</Button>
    <Button busy={action.busy} onclick={cancel}>{t('app.cancel')}</Button>
  {:else if action.busy && !cancelled}
    <Loading />
    <p>{t('export.wait')}</p>
    <Button onclick={cancel}>{t('app.cancel')}</Button>
  {:else}
    <p>{t('export.what')}</p>
    <Checkbox label={t('export.withSocial')} bind:checked={withSocial} />
    <p class="rounded-tile bg-danger-soft p-4 text-danger-ink">{t('export.warning')}</p>
    <Button kind="primary" busy={action.busy} onclick={prepare}>{t('export.prepare')}</Button>
  {/if}
</Screen>
