<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { fitness, Source } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import Guided from '../gym/Guided.svelte';
  import GymSets from '../gym/GymSets.svelte';
  import RestBar from '../gym/RestBar.svelte';
  import Clock from './Clock.svelte';
  import Finish from './Finish.svelte';
  import { nameOf, openSession, timed, withGym } from './open';

  const source = new Source(openSession);
  const action = new Action();
  const open = $derived(source.value);
  let finishing = $state(false);
  const guided = $derived(open?.session.gym?.sessionType === 'GUIDED_WORKOUT' && !finishing);

  const change = (name: 'session_pause' | 'session_resume', sessionId: string) =>
    action.run(async () => {
      source.value = timed(await call(name, { sessionId }));
    });

  async function discard(sessionId: string, asks = true) {
    const place = router.screen;
    const sure =
      !asks ||
      (await router.confirm(t('session.discard.title'), [t('session.discard.text')], t('session.discard')));
    if (!sure) return;
    await action.run(async () => {
      await call('session_discard', { sessionId });
      fitness.changed();
      await router.close(place);
    });
  }
</script>

{#if guided && open?.session.gym}
  <Guided
    {open}
    gym={open.session.gym}
    {action}
    changed={(now) => (source.value = now)}
    check={() => (finishing = true)}
    {discard}
  />
{:else}
  <Screen title={open ? nameOf(open.session) : t('session.title')}>
    <ErrorBox error={source.error} retry={source.reload} busy={source.busy} />
    <ErrorBox error={action.error} />
    {#if open}
      {const session = $derived(open.session)}
      <div class="flex flex-col items-center gap-1 glow px-4 py-8">
        <p class="text-6xl font-bold tracking-tighter"><Clock {...open} /></p>
        <p role="status" class="text-muted">{session.state === 'PAUSED' ? t('session.paused') : ''}</p>
      </div>
      {#if session.timeUncertain}<p role="status">{t('session.uncertain')}</p>{/if}
      {#if finishing}
        <Finish {...open} cancel={() => (finishing = false)} />
      {:else}
        {#if session.gym}
          <RestBar gym={session.gym} {action} changed={(gym) => (source.value = withGym(open, gym))} />
          <GymSets gym={session.gym} editing changed={(gym) => (source.value = withGym(open, gym))} />
        {/if}
        {#if session.state === 'PAUSED'}
          <Button
            kind="primary"
            busy={action.busy}
            onclick={() => change('session_resume', session.sessionId)}
          >
            {t('session.resume')}
          </Button>
        {:else}
          <Button busy={action.busy} onclick={() => change('session_pause', session.sessionId)}>
            {t('session.pause')}
          </Button>
        {/if}
        <Button kind={session.gym ? 'primary' : 'secondary'} onclick={() => (finishing = true)}>
          {t('session.finish')}
        </Button>
        <Button kind="quiet" busy={action.busy} onclick={() => discard(session.sessionId)}>
          {t('session.discard')}
        </Button>
      {/if}
    {:else if open === null}
      <Empty text={t('session.none')} />
    {:else if source.busy}
      <Loading />
    {/if}
  </Screen>
{/if}
