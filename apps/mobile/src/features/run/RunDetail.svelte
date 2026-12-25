<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { fitness, Source } from '../../lib/fitness.svelte';
  import { formatNumber, t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { clock, pace } from '../../lib/values';
  import RouteShape from './RouteShape.svelte';

  /** The part of a finished activity that only a recorded run has. */
  let { id }: { id: string } = $props();
  // Not remembered: every visit begins with both ends hidden.
  let whole = $state(false);
  let hidden = $state(false);
  const run = new Source(() => call('run_get', { sessionId: id }));
  const route = new Source(() => call('run_route', { sessionId: id, whole }));
  const action = new Action();

  async function remove() {
    const label = t('run.route.delete');
    if (!(await router.confirm(`${label}?`, [t('run.route.delete.text')], label))) return;
    await action.run(async () => {
      await call('run_delete_route', { sessionId: id });
      fitness.changed();
    });
  }

  function show(ends: boolean) {
    whole = ends;
    hidden = false;
  }
</script>

<Loaded source={run}>
  {#snippet children(detail)}
    {#if detail.noSignalMs > 0}<p>{t('run.gap.signal', { time: clock(detail.noSignalMs) })}</p>{/if}
    {#if detail.gapMs > 0}<p>{t('run.gap.lost', { time: clock(detail.gapMs) })}</p>{/if}
    {#if detail.splits.length}
      <Section title={t('run.splits')}>
        <table class="w-full wrap-normal overflow-hidden rounded-2xl border border-line bg-surface text-left">
          <thead class="text-sm text-muted">
            <tr>
              <th scope="col" class="px-4 py-2 font-medium">km</th>
              <th scope="col" class="px-4 py-2 font-medium">{t('run.time')}</th>
              <th scope="col" class="px-4 py-2 font-medium">{t('activity.pace')}</th>
            </tr>
          </thead>
          <tbody class="tabular-nums">
            {#each detail.splits as split (split.position)}
              <tr class="border-t border-line">
                <th scope="row" class="px-4 py-2 font-semibold">
                  {split.distanceM < 1000 ? formatNumber(split.distanceM / 1000, 2) : split.position}
                </th>
                <td class="px-4 py-2">{clock(split.activeMs)}</td>
                <td class="px-4 py-2">
                  {split.paceSPerKm === null ? t('run.unavailable') : pace(split.paceSPerKm)}
                  {#if split.hasGap}
                    <span class="block text-sm text-muted">{t('run.split.gap')}</span>
                  {/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </Section>
    {/if}
  {/snippet}
</Loaded>
<Section title={t('run.route')}>
  <ErrorBox error={action.error} />
  {#if hidden}
    <Button onclick={() => show(false)}>{t('run.route.show')}</Button>
  {:else}
    <Loaded source={route}>
      {#snippet children({ state, shape })}
        {#if state === 'AVAILABLE' && shape}
          <RouteShape {shape} />
          <!-- Says what is drawn now, not what was asked for. -->
          <p role="status">{t(shape.start ? 'run.route.whole' : 'run.route.trimmed')}</p>
          <Button busy={route.busy} onclick={() => show(!shape.start)}>
            {t(shape.start ? 'run.route.hideEnds' : 'run.route.showWhole')}
          </Button>
          <Button onclick={() => (hidden = true)}>{t('run.route.hide')}</Button>
        {:else if state !== 'AVAILABLE'}
          <p>{t(`run.route.${state}`)}</p>
          {#if state === 'ENDS_ONLY'}
            <Button busy={route.busy} onclick={() => show(true)}>{t('run.route.showWhole')}</Button>
          {/if}
        {/if}
      {/snippet}
    </Loaded>
  {/if}
  {#if run.value && !run.value.routeDeleted}
    <p class="text-sm text-muted">{t('run.route.private')}</p>
    <Button kind="quiet" busy={action.busy} onclick={remove}>{t('run.route.delete')}</Button>
  {/if}
</Section>
