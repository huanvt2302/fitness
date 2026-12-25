<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import SavedNote from '../../lib/components/SavedNote.svelte';
  import Switch from '../../lib/components/Switch.svelte';
  import { isOutdated } from '../../lib/errors';
  import { t } from '../../lib/i18n';
  import type { MyProfile, UpdateProfileRequest } from '../../lib/ipc';
  import { me } from '../../lib/me.svelte';
  import { notice } from '../../lib/notice.svelte';
  import { router } from '../../lib/router.svelte';
  import AudienceChoice from '../feed/AudienceChoice.svelte';

  type Props = { profile: MyProfile; load: () => Promise<unknown>; loading: boolean };
  let { profile, load, loading }: Props = $props();

  type Choices = Partial<Pick<UpdateProfileRequest, 'searchable' | 'defaultVisibility'>>;

  /** One for both, because each change makes another one on its way outdated. */
  const saving = new Action();
  /** The last choices while they are being saved. */
  let wanted = $state.raw<Choices>({});
  /** The privacy revision that the choices were made on. */
  let seen = 0;
  /** Choices whose saving has not ended. */
  let open = $state(0);
  const unsure = $derived(me.unsure || me.isChoosing(open));

  async function send() {
    const { privacyRevision } = await me.update({ ...wanted, privacyRevision: seen });
    // Otherwise another phone has changed something that was not shown when the next choice was made.
    if (privacyRevision === seen + 1) seen = privacyRevision;
  }

  /** Ends on the values that the server confirmed, or on none while they are not known. */
  async function save(choice: Choices) {
    if (!open++) seen = profile.privacyRevision;
    wanted = { ...wanted, ...choice };
    const screen = router.screen;
    await me.choosing(() => saving.runLast(send));
    if (--open) return;
    wanted = {};
    if (saving.error && screen !== router.screen)
      notice.show(t(isOutdated(saving.error) ? 'edit.late' : 'settings.late'));
  }

  async function readAgain() {
    await load();
    if (!me.unsure) saving.error = undefined;
  }
</script>

<ErrorBox error={saving.error} />
{#if unsure}
  <div class="flex flex-col gap-3 rounded-2xl border border-control p-4">
    <p role="status">{t('settings.unsure')}</p>
    <Button busy={loading || saving.busy} onclick={readAgain}>{t('app.retry')}</Button>
  </div>
{:else}
  <SavedNote savedAtMs={me.savedAtMs} />
{/if}
<Switch
  label={t('settings.searchable')}
  hint={t('settings.searchable.hint')}
  on={unsure ? undefined : profile.searchable}
  busy={wanted.searchable !== undefined}
  onchange={(searchable) => void save({ searchable })}
/>
<AudienceChoice
  label={t('settings.audience')}
  hint={t('settings.audience.hint')}
  bind:value={
    () => wanted.defaultVisibility ?? (unsure ? undefined : profile.defaultVisibility),
    (defaultVisibility = 'ONLY_ME') => (wanted = { ...wanted, defaultVisibility })
  }
  onchange={(defaultVisibility) => void save({ defaultVisibility })}
/>
