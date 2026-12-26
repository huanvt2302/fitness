<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Checkbox from '../../lib/components/Checkbox.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { fitness } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';

  /** `before`: the service of an earlier agreement, when it was another one. */
  let { service, before }: { service: string; before?: string | undefined } = $props();
  const action = new Action();
  let afterEachWorkout = $state(false);

  const agree = () =>
    action.run(async () => {
      await call('coach_agree', { service, afterEachWorkout });
      fitness.changed();
      await router.refocus();
    });
</script>

<Section title={t('coach.agree.title')}>
  {#if before}<p role="status">{t('coach.agree.changed', { before, service })}</p>{/if}
  <p>{t('coach.agree.what')}</p>
  <ul class="flex list-disc flex-col gap-1 pl-5">
    <li>{t('coach.agree.plan')}</li>
    <li>{t('coach.agree.review')}</li>
    <li>{t('coach.agree.where', { service })}</li>
    <li>{t('coach.agree.not')}</li>
    <li>{t('coach.agree.stop')}</li>
  </ul>
  <Checkbox label={t('coach.agree.each')} bind:checked={afterEachWorkout} />
  <ErrorBox error={action.error} />
  <Button kind="primary" busy={action.busy} onclick={agree}>{t('coach.agree', { service })}</Button>
</Section>
