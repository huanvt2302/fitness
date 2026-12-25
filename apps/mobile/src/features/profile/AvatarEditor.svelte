<script lang="ts">
  import type { Action } from '../../lib/action.svelte';
  import Avatar from '../../lib/components/Avatar.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Section from '../../lib/components/Section.svelte';
  import SmallPicture from '../../lib/components/SmallPicture.svelte';
  import type { Draft } from '../../lib/draft.svelte';
  import { t } from '../../lib/i18n';
  import type { MyProfile } from '../../lib/ipc';
  import { me } from '../../lib/me.svelte';
  import { notice } from '../../lib/notice.svelte';
  import { draftPicture } from '../../lib/pictures';
  import { router } from '../../lib/router.svelte';
  import { savePicture } from './picture';

  /** `busy`: the form below is saving, perhaps this picture. */
  type Props = { profile: MyProfile; draft: Draft; action: Action; busy: boolean };
  let { profile, draft, action, busy }: Props = $props();

  function choose(from: 'media_pick' | 'media_capture') {
    action.error = undefined;
    void draft.choose(from);
  }

  function discard() {
    action.error = undefined;
    draft.discard();
  }

  const save = () =>
    action.run(async () => {
      if (!draft.picture) return;
      await savePicture(draft);
      notice.show(t('profile.picture.saved'));
    });

  async function remove() {
    const text = [t('profile.picture.remove.text')];
    if (!(await router.confirm(t('profile.picture.remove.title'), text, t('profile.picture.remove')))) return;
    await action.run(async () => {
      await savePicture();
      notice.show(t('profile.picture.removed'));
    });
  }
</script>

<Section title={t('profile.picture')}>
  <ErrorBox error={draft.action.error} text={draft.errorText} />
  <ErrorBox error={action.error} />
  <div class="flex items-center gap-4">
    {#if draft.picture}
      <SmallPicture src={draftPicture(draft.picture.draftId)} size={96} alt={t('compose.preview')} round />
    {:else}
      <Avatar user={profile} size={96} alt={t('profile.picture')} />
    {/if}
    <p class="min-w-0 text-sm text-muted">{t('profile.picture.note')}</p>
  </div>
  <div class="flex flex-wrap gap-3 *:flex-1 *:basis-40">
    {#if draft.picture}
      <Button kind="primary" busy={action.busy || busy} onclick={save}>{t('profile.picture.save')}</Button>
      <Button busy={action.busy || busy} onclick={discard}>{t('app.cancel')}</Button>
    {:else}
      <Button icon="photo" busy={draft.action.busy} onclick={() => choose('media_pick')}>
        {t('compose.pick')}
      </Button>
      <Button icon="camera" busy={draft.action.busy} onclick={() => choose('media_capture')}>
        {t('compose.capture')}
      </Button>
      {#if profile.avatarVersion || me.unsure}
        <Button icon="close" busy={action.busy || busy} onclick={remove}>
          {t('profile.picture.remove')}
        </Button>
      {/if}
    {/if}
  </div>
</Section>
