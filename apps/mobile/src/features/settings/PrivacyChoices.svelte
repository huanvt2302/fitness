<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import SavedNote from '../../lib/components/SavedNote.svelte';
  import Switch from '../../lib/components/Switch.svelte';
  import { t } from '../../lib/i18n';
  import type { MyProfile, PostVisibility } from '../../lib/ipc';
  import { me } from '../../lib/me.svelte';
  import AudienceChoice from '../feed/AudienceChoice.svelte';

  let { profile }: { profile: MyProfile } = $props();

  const finding = new Action();
  const sharing = new Action();
  /** The last choice while it is being saved. */
  let wanted = $state<PostVisibility>();

  const saveSearchable = (searchable: boolean) => finding.run(() => me.update({ searchable }));

  /** Ends on the value that the server confirmed, also after an error. */
  async function saveAudience(defaultVisibility: PostVisibility) {
    if (await sharing.runLast(() => me.update({ defaultVisibility }))) wanted = undefined;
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
  bind:value={() => wanted ?? profile.defaultVisibility, (value) => (wanted = value)}
  onchange={(value) => void saveAudience(value)}
/>
