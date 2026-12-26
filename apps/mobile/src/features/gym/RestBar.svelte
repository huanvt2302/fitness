<script lang="ts">
  import type { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import { t } from '../../lib/i18n';
  import { call, type GymWorkout } from '../../lib/ipc';
  import { clock } from '../../lib/values';

  const MAX_SECONDS = 900;
  const MORE_SECONDS = 30;

  type Props = { gym: GymWorkout; action: Action; changed: (gym: GymWorkout) => void };
  let { gym, action, changed }: Props = $props();
  let now = $state(Date.now());
  $effect(() => {
    if (gym.restEndsAtMs === null) return;
    now = Date.now();
    const timer = setInterval(() => (now = Date.now()), 500);
    return () => clearInterval(timer);
  });
  const left = $derived(gym.restEndsAtMs === null ? 0 : Math.ceil((gym.restEndsAtMs - now) / 1000));

  const rest = (seconds: number) =>
    action.run(async () => {
      changed(await call('gym_rest', { sessionId: gym.sessionId, seconds }));
    });
</script>

{#if left > 0}
  <div
    class="sticky top-2 z-10 flex flex-wrap items-center gap-3 rounded-card bg-accent-soft p-4 shadow-float"
  >
    <p class="flex-1 text-2xl font-bold tracking-tight">
      {t('gym.rest')}
      <span role="timer" aria-live="off" class="tabular-nums">{clock(left * 1000)}</span>
    </p>
    <Button busy={action.busy} onclick={() => rest(Math.min(left + MORE_SECONDS, MAX_SECONDS))}>
      {t('gym.rest.more')}
    </Button>
    <Button busy={action.busy} onclick={() => rest(0)}>{t('gym.rest.end')}</Button>
  </div>
{/if}
