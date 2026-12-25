<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import SavedNote from '../../lib/components/SavedNote.svelte';
  import Switch from '../../lib/components/Switch.svelte';
  import { t } from '../../lib/i18n';
  import type { MyProfile } from '../../lib/ipc';
  import { me } from '../../lib/me.svelte';
  import AudienceChoice from '../feed/AudienceChoice.svelte';

  let { profile }: { profile: MyProfile } = $props();

  const finding = new Action();
  const sharing = new Action();
  let audience = $state(untrack(() => profile.defaultVisibility));

  const saveSearchable = (searchable: boolean) => finding.run(() => me.update({ searchable }));

  /** Ends on the value that the server confirmed, also after an error. */
  async function saveAudience() {
    const ended = await sharing.runLast(() => me.update({ defaultVisibility: audience }));
    if (ended) audience = me.profile?.defaultVisibility ?? audience;
  }
</script>

<SavedNote savedAtMs={me.savedAtMs} />
<ErrorBox error={finding.error ?? sharing.error} />
<Switch
  label={t('settings.searchable')}
  hint={t('settings.searchable.hint')}
  on={profile.searchable}
  busy={finding.busy}
  onchange={(searchable) => void saveSearchable(searchable)}
/>
<AudienceChoice
  label={t('settings.audience')}
  hint={t('settings.audience.hint')}
  bind:value={audience}
  onchange={() => void saveAudience()}
/>
