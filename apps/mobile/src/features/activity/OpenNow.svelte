<script lang="ts">
  import Button from '../../lib/components/Button.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { t } from '../../lib/i18n';
  import type { ActiveRun } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { clock } from '../../lib/values';
  import Clock from './Clock.svelte';
  import { nameOf, type Timed } from './open';

  let { run, open }: { run: ActiveRun | null; open: Timed | null } = $props();
  const paused = $derived((run ?? open?.session)?.state === 'PAUSED');
</script>

<Section title={t('activity.open')}>
  <div class="flex flex-col gap-3 rounded-2xl border-2 border-accent bg-surface p-4">
    <p class="font-semibold">{open ? nameOf(open.session) : t('run.title')}</p>
    <p class="text-3xl font-bold">
      {#if open}<Clock {...open} />{:else if run}{clock(run.activeMs)}{/if}
    </p>
    {#if paused}<p class="text-muted">{t('session.paused')}</p>{/if}
    <Button kind="primary" onclick={() => void router.push({ name: open ? 'session' : 'run' })}>
      {t('plan.continue')}
    </Button>
  </div>
</Section>
