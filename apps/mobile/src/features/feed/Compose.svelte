<script lang="ts">
  import { onMount, untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Choices from '../../lib/components/Choices.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { Draft } from '../../lib/draft.svelte';
  import { fieldText } from '../../lib/errors';
  import { groups } from '../../lib/groups.svelte';
  import { t } from '../../lib/i18n';
  import { call, type GroupRef, type PostVisibility } from '../../lib/ipc';
  import { me } from '../../lib/me.svelte';
  import { notice } from '../../lib/notice.svelte';
  import { draftPicture } from '../../lib/pictures';
  import { posts } from '../../lib/posts.svelte';
  import { router } from '../../lib/router.svelte';
  import { wrong } from '../../lib/values';
  import { groupName } from '../groups/texts';
  import AudienceChoice from './AudienceChoice.svelte';
  import Picture from './Picture.svelte';

  let { group }: { group?: GroupRef | undefined } = $props();

  const draft = new Draft();
  const action = new Action();
  let caption = $state('');
  /** Unknown until the person's default was read, so that the choice never changes by itself on the screen. */
  let visibility = $state<PostVisibility>();
  let groupId = $state(untrack(() => group?.id));
  /** Also the one that the person comes from when the list could not be read. */
  const offered = $derived.by<GroupRef[]>(() => {
    const own = groups.view?.lists.groups ?? [];
    return group && !own.some(({ id }) => id === group.id) ? [group, ...own] : own;
  });
  const audiences = $derived<PostVisibility[]>([
    'ONLY_ME',
    'FRIENDS',
    'CLOSE_FRIENDS',
    ...(offered.length ? (['SELECTED_GROUP'] as const) : []),
  ]);
  const chosen = $derived(offered.find(({ id }) => id === groupId));

  onMount(async () => {
    await Promise.all([me.load(), groups.loadList()].map((work) => work.catch(() => undefined)));
    visibility = group ? 'SELECTED_GROUP' : me.startAudience;
  });

  function choose(from: 'media_pick' | 'media_capture') {
    action.error = undefined;
    void draft.choose(from);
  }

  const publish = () =>
    action.run(async () => {
      draft.action.error = undefined;
      if (!draft.picture || !visibility) return;
      const isForGroup = visibility === 'SELECTED_GROUP';
      if (isForGroup && !groupId) throw wrong('groupId', 'required');
      const { draftId } = draft.picture;
      const screen = router.screen;
      await posts.setPending(
        call('post_publish', {
          draftId,
          caption,
          visibility,
          groupId: isForGroup ? (groupId ?? null) : null,
        }),
      );
      draft.release();
      await router.close(screen);
      notice.show(t('compose.queued'));
    });
</script>

<Screen title={t('compose.title')}>
  <ErrorBox error={draft.action.error} text={draft.errorText} />
  {#if draft.picture}
    {const { draftId, width, height } = $derived(draft.picture)}
    {#key draftId}
      <div class="overflow-hidden rounded-3xl border border-line">
        <Picture src={draftPicture(draftId)} {width} {height} alt={t('compose.preview')} />
      </div>
    {/key}
  {/if}
  <div class="flex flex-wrap gap-3 *:flex-1 *:basis-40">
    <Button icon="photo" busy={draft.action.busy} onclick={() => choose('media_pick')}>
      {t(draft.picture ? 'compose.replace' : 'compose.pick')}
    </Button>
    <Button icon="camera" busy={draft.action.busy} onclick={() => choose('media_capture')}>
      {t('compose.capture')}
    </Button>
    {#if draft.picture}
      <Button icon="close" busy={action.busy} onclick={draft.discard}>{t('compose.discard')}</Button>
    {/if}
  </div>
  <p class="text-sm text-muted">{t('compose.privacy')}</p>
  {#if visibility}
    <Form {action} shown={['caption', 'groupId']} onsubmit={publish}>
      <Field
        label={t('compose.caption')}
        bind:value={caption}
        error={fieldText(action.error, 'caption')}
        multiline
      />
      <AudienceChoice bind:value={visibility} {audiences} />
      {#if visibility === 'SELECTED_GROUP'}
        <Choices
          label={t('audience.group')}
          options={offered.map(({ id, name }) => ({ value: id, label: groupName(name) }))}
          bind:value={groupId}
          error={groupId ? undefined : fieldText(action.error, 'groupId')}
        />
      {/if}
      <p role="status" class="flex gap-2 rounded-2xl bg-accent-soft p-4 font-semibold text-accent-ink">
        <Icon name={visibility === 'ONLY_ME' ? 'lock' : 'friends'} />
        <span class="min-w-0">
          {visibility === 'SELECTED_GROUP' && !chosen
            ? t('compose.audience.noGroup')
            : t(`compose.audience.${visibility}`, { group: groupName(chosen?.name) })}
        </span>
      </p>
      {#if draft.picture}
        <Button kind="primary" type="submit" busy={action.busy}>{t('compose.publish')}</Button>
      {:else}
        <p class="text-center text-muted">{t('compose.first')}</p>
      {/if}
    </Form>
  {:else}
    <Loading />
  {/if}
</Screen>
