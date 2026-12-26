<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Switch from '../../lib/components/Switch.svelte';
  import { t } from '../../lib/i18n';
  import { call, type WidgetSettings, type WidgetStatus } from '../../lib/ipc';

  const loading = new Action();
  const action = new Action();
  let status = $state.raw<WidgetStatus>();

  const load = () => loading.read(async () => void (status = await call('widget_status')));
  const update = (settings: WidgetSettings) =>
    action.run(async () => void (status = await call('widget_update', settings)));
  const add = () => action.run(async () => void (await call('widget_add')));

  onMount(() => void load());
</script>

<!-- Android's own question about adding covers the app, so the answer shows when the app is back. -->
<svelte:document onvisibilitychange={() => !document.hidden && void load()} />

<Screen title={t('widget.title')}>
  <ErrorBox error={loading.error} retry={load} busy={loading.busy} />
  <ErrorBox error={action.error} />
  {#if status}
    {const { settings, canAdd, placed } = $derived(status)}
    <p>{t('widget.seen')}</p>
    <Switch
      label={t('widget.companion')}
      hint={t('widget.companion.hint')}
      on={settings.showCompanion}
      busy={action.busy}
      onchange={(showCompanion) => void update({ ...settings, showCompanion })}
    />
    <Switch
      label={t('widget.week')}
      hint={t('widget.week.hint')}
      on={settings.showWeek}
      busy={action.busy}
      onchange={(showWeek) => void update({ ...settings, showWeek })}
    />
    <Switch
      label={t('widget.plan')}
      hint={t('widget.plan.hint')}
      on={settings.showPlan}
      busy={action.busy}
      onchange={(showPlan) => void update({ ...settings, showPlan })}
    />
    {#if !settings.showCompanion && !settings.showWeek && !settings.showPlan}<p class="text-muted">
        {t('widget.off')}
      </p>{/if}
    {#if placed}
      <p role="status" class="font-semibold">{t('widget.placed')}</p>
    {:else if canAdd}
      <Button kind="primary" busy={action.busy} onclick={add}>{t('widget.add')}</Button>
    {:else}
      <p>{t('widget.byHand')}</p>
    {/if}
  {:else if loading.busy}
    <Loading />
  {/if}
</Screen>
