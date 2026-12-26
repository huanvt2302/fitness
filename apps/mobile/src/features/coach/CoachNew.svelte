<script lang="ts">
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { Source } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import CoachForm from './CoachForm.svelte';

  const source = new Source(() => call('coach_get'));
</script>

<Screen title={t('coach.new')}>
  <Loaded {source}>
    {#snippet children({ profile, plan })}<CoachForm {profile} hasPlan={plan !== null} />{/snippet}
  </Loaded>
</Screen>
