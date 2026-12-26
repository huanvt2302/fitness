<script lang="ts">
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { Source } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import CoachForm from './CoachForm.svelte';

  const source = new Source(async () => {
    const [{ plan }, personal] = await Promise.all([call('coach_get'), call('personal_get')]);
    return { hasPlan: plan !== null, personal };
  });
</script>

<Screen title={t('coach.new')}>
  <Loaded {source}>
    {#snippet children({ personal, hasPlan })}<CoachForm {personal} {hasPlan} />{/snippet}
  </Loaded>
</Screen>
