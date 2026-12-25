<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import SavedNote from '../../lib/components/SavedNote.svelte';
  import Switch from '../../lib/components/Switch.svelte';
  import { t } from '../../lib/i18n';
  import type { MyProfile, PostVisibility } from '../../lib/ipc';
  import { me } from '../../lib/me.svelte';
  import AudienceChoice from '../feed/AudienceChoice.svelte';

  type Props = { profile: MyProfile; load: () => Promise<unknown>; loading: boolean };
  let { profile, load, loading }: Props = $props();

  const finding = new Action();
  const sharing = new Action();
  /** The last choice while it is being saved. */
  let wanted = $state<PostVisibility>();

  async function saveSearchable(searchable: boolean) {
    sharing.error = undefined;
    await finding.run(() => me.update({ searchable }));
  }

  /** Ends on the value that the server confirmed, or on none while it is not known. */
  async function saveAudience(defaultVisibility: PostVisibility) {
    finding.error = undefined;
    if (await sharing.runLast(() => me.update({ defaultVisibility }))) wanted = undefined;
  }

  async function readAgain() {
    await load();
    if (!me.unsure) finding.error = sharing.error = undefined;
  }
</script>

<ErrorBox error={finding.error ?? sharing.error} />
{#if me.unsure}
  <div class="flex flex-col gap-3 rounded-2xl border border-control p-4">
    <p role="status">{t('settings.unsure')}</p>
    <Button busy={loading || finding.busy || sharing.busy} onclick={readAgain}>{t('app.retry')}</Button>
  </div>
{:else}
  <SavedNote savedAtMs={me.savedAtMs} />
{/if}
<Switch
  label={t('settings.searchable')}
  hint={t('settings.searchable.hint')}
  on={me.unsure ? undefined : profile.searchable}
  busy={finding.busy}
  onchange={(searchable) => void saveSearchable(searchable)}
/>
<AudienceChoice
  label={t('settings.audience')}
  hint={t('settings.audience.hint')}
  bind:value={
    () => wanted ?? (me.unsure ? undefined : profile.defaultVisibility), (value) => (wanted = value)
  }
  onchange={(value) => void saveAudience(value)}
/>
