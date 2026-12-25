<script lang="ts">
  import { onMount } from 'svelte';

  import Button from '../../lib/components/Button.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { t } from '../../lib/i18n';
  import { reportProblem } from '../../lib/problems';
  import { router } from '../../lib/router.svelte';

  let { error, reset }: { error: unknown; reset: () => void } = $props();

  onMount(() => reportProblem(error));

  async function home() {
    await router.home();
    // The first screen itself may have failed.
    reset();
  }
</script>

<Screen title={t('problems.title')} back={false}>
  <p role="alert">{t('problems.screen')}</p>
  <Button kind="primary" onclick={reset}>{t('app.retry')}</Button>
  <Button onclick={() => void home()}>{t('problems.home')}</Button>
</Screen>
