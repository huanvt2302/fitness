<script lang="ts">
  import { untrack } from 'svelte';

  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { t } from '../../lib/i18n';
  import type { OccurrenceRef } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { run } from '../../lib/run.svelte';
  import { session } from '../../lib/session.svelte';
  import OpenRun from './OpenRun.svelte';
  import StartRun from './StartRun.svelte';

  let { occurrence }: { occurrence?: OccurrenceRef | undefined } = $props();
  const place = router.screen;
  /** The run that was open on this screen. One that ended before is not shown again. */
  let seen: string | undefined;

  /** Also when the run was finished from the notification. */
  $effect(() => {
    if (run.open) seen = run.open.sessionId;
    else if (run.last?.state === 'COMPLETED' && run.last.sessionId === seen) {
      const id = run.last.sessionId;
      seen = undefined;
      const canRead = untrack(() => session.status?.session === 'SIGNED_IN');
      void router.close(place, canRead ? { name: 'activity-view', id } : undefined);
    }
  });
</script>

<Screen title={t('run.title')}>
  <ErrorBox error={run.watching.error} retry={run.watch} busy={run.watching.busy} />
  {#if run.open}<OpenRun open={run.open} />{:else}<StartRun {occurrence} />{/if}
</Screen>
