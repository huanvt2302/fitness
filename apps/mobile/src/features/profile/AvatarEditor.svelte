<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Avatar from '../../lib/components/Avatar.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { Draft } from '../../lib/draft.svelte';
  import { t } from '../../lib/i18n';
  import { call, type MyProfile } from '../../lib/ipc';
  import { me } from '../../lib/me.svelte';
  import { notice } from '../../lib/notice.svelte';
  import { draftPicture } from '../../lib/pictures';
  import { posts } from '../../lib/posts.svelte';
  import { router } from '../../lib/router.svelte';

  let { profile }: { profile: MyProfile } = $props();

  const draft = new Draft();
  const action = new Action();

  async function set(draftId: string | null) {
    me.set(await call('profile_set_avatar', { draftId }));
    // Open lists of one's own posts still name the old picture.
    posts.changed();
  }

  const save = () =>
    action.run(async () => {
      if (!draft.picture) return;
      await set(draft.picture.draftId);
      draft.discard();
      notice.show(t('profile.picture.saved'));
    });

  async function remove() {
    const text = [t('profile.picture.remove.text')];
    if (!(await router.confirm(t('profile.picture.remove.title'), text, t('profile.picture.remove')))) return;
    await action.run(async () => {
      await set(null);
      notice.show(t('profile.picture.removed'));
    });
  }
</script>

<Section title={t('profile.picture')}>
  <ErrorBox error={draft.action.error} text={draft.errorText} />
  <ErrorBox error={action.error} />
  <div class="flex items-center gap-4">
    {#if draft.picture}
      <img
        src={draftPicture(draft.picture.draftId)}
        alt={t('compose.preview')}
        width="96"
        height="96"
        class="size-24 shrink-0 rounded-full bg-accent-soft object-cover"
      />
    {:else}
      <Avatar user={profile} size={96} alt={t('profile.picture')} />
    {/if}
    <p class="min-w-0 text-sm text-muted">{t('profile.picture.note')}</p>
  </div>
  <div class="flex flex-wrap gap-3 *:flex-1 *:basis-40">
    {#if draft.picture}
      <Button kind="primary" busy={action.busy} onclick={save}>{t('profile.picture.save')}</Button>
      <Button busy={action.busy} onclick={draft.discard}>{t('app.cancel')}</Button>
    {:else}
      <Button icon="photo" busy={draft.action.busy} onclick={() => draft.choose('media_pick')}>
        {t('compose.pick')}
      </Button>
      <Button icon="camera" busy={draft.action.busy} onclick={() => draft.choose('media_capture')}>
        {t('compose.capture')}
      </Button>
      {#if profile.avatarVersion}
        <Button icon="close" busy={action.busy} onclick={remove}>{t('profile.picture.remove')}</Button>
      {/if}
    {/if}
  </div>
</Section>
