<script lang="ts">
  import { onMount, untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Avatar from '../../lib/components/Avatar.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Icon, { type IconName } from '../../lib/components/Icon.svelte';
  import IconButton from '../../lib/components/IconButton.svelte';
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
  import { groupName } from '../groups/texts';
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
  const isForGroup = $derived(visibility === 'SELECTED_GROUP');
  const inGroup = $derived({ group: groupName(offered.find(({ id }) => id === groupId)?.name) });

  onMount(async () => {
    await Promise.all([me.load(), groups.loadList()].map((work) => work.catch(() => undefined)));
    visibility = group ? 'SELECTED_GROUP' : me.startAudience;
  });

  function choose(from: 'media_pick' | 'media_capture') {
    action.error = undefined;
    void draft.choose(from);
  }

  /** One sheet for everything, with each group by its name. */
  async function chooseAudience() {
    const people = (['ONLY_ME', 'FRIENDS', 'CLOSE_FRIENDS'] as const).map((value) => ({
      value,
      label: t(`audience.${value}`),
      hint: t(`audience.${value}.hint`),
      chosen: visibility === value,
    }));
    const inGroups = offered.map(({ id, name }) => ({
      value: id,
      label: groupName(name),
      hint: t('audience.SELECTED_GROUP.hint'),
      chosen: isForGroup && groupId === id,
    }));
    const chosen = await router.ask({
      title: t('audience.title'),
      text: [],
      choices: [...people, ...inGroups],
    });
    if (!chosen) return;
    const audience = people.find(({ value }) => value === chosen)?.value;
    visibility = audience ?? 'SELECTED_GROUP';
    if (!audience) groupId = chosen;
  }

  const publish = () =>
    action.run(async () => {
      draft.action.error = undefined;
      if (!draft.picture || !visibility) return;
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

{#snippet seenBy()}
  <p role="status" class="text-sm font-medium">
    {t(`compose.audience.${visibility ?? 'ONLY_ME'}`, inGroup)}
  </p>
{/snippet}

{#snippet source(icon: IconName, label: string, from: 'media_pick' | 'media_capture')}
  <button
    type="button"
    class="flex min-h-32 press flex-col items-center justify-center gap-2 rounded-tile bg-accent-soft p-3 text-center font-semibold text-accent-ink"
    aria-disabled={draft.action.busy || undefined}
    onclick={() => !draft.action.busy && choose(from)}
  >
    <Icon name={icon} size={32} />{label}
  </button>
{/snippet}

<Screen title={t('compose.title')}>
  <ErrorBox error={draft.action.error} text={draft.errorText} />
  {#if visibility}
    <Form {action} shown={['caption']} onsubmit={publish}>
      <div class="flex flex-col gap-3 card p-4">
        <div class="flex items-center gap-3">
          {#if me.profile}<Avatar user={me.profile} />{/if}
          <div class="min-w-0">
            {#if me.profile}<p class="font-semibold">{me.profile.displayName}</p>{/if}
            <button
              type="button"
              class="-my-1.5 flex min-h-12 items-center text-left text-sm"
              aria-label={t('compose.audience.change', {
                audience: isForGroup ? inGroup.group : t(`audience.${visibility}`),
              })}
              onclick={() => void chooseAudience()}
            >
              <span class="flex items-center gap-1.5 rounded-full bg-soft px-3 py-1 font-medium">
                <Icon name={visibility === 'ONLY_ME' ? 'lock' : 'friends'} size={16} />
                <span class="min-w-0">{isForGroup ? inGroup.group : t(`audience.${visibility}`)}</span>
                <span class="rotate-90"><Icon name="next" size={14} /></span>
              </span>
            </button>
          </div>
        </div>
        <Field
          label={t('compose.caption')}
          placeholder={t('compose.words')}
          bind:value={caption}
          error={fieldText(action.error, 'caption')}
          bare
        />
        {#if draft.picture}
          {const { draftId, width, height } = $derived(draft.picture)}
          {#key draftId}
            <div class="relative overflow-hidden rounded-tile">
              <Picture src={draftPicture(draftId)} {width} {height} alt={t('compose.preview')} />
              <div class="absolute top-2 right-2 rounded-full bg-surface shadow-card">
                <IconButton
                  icon="close"
                  label={t('compose.discard')}
                  busy={action.busy}
                  onclick={() => void draft.discard()}
                />
              </div>
            </div>
          {/key}
          <div class="-mx-3 -mb-2 flex">
            <IconButton
              icon="photo"
              label={t('compose.replace')}
              busy={draft.action.busy}
              onclick={() => choose('media_pick')}
            />
            <IconButton
              icon="camera"
              label={t('compose.capture')}
              busy={draft.action.busy}
              onclick={() => choose('media_capture')}
            />
          </div>
        {:else}
          <div class="grid grid-cols-[repeat(auto-fit,minmax(min(100%,7rem),1fr))] gap-3">
            {@render source('photo', t('compose.pick'), 'media_pick')}
            {@render source('camera', t('compose.capture'), 'media_capture')}
          </div>
        {/if}
      </div>
      <p class="flex gap-2 px-1 text-sm text-muted">
        <Icon name="lock" size={18} /><span class="min-w-0">{t('compose.privacy')}</span>
      </p>
      {#if draft.picture}
        <div
          class="sticky bottom-[calc(0.75rem+env(safe-area-inset-bottom))] flex flex-wrap items-center justify-between gap-3 rounded-card bg-surface p-3 pl-5 shadow-float"
        >
          <div class="min-w-0 flex-1 basis-40">{@render seenBy()}</div>
          <Button kind="primary" type="submit" busy={action.busy}>{t('compose.publish')}</Button>
        </div>
      {:else}
        <div class="flex flex-col gap-1 px-1 text-center">
          {@render seenBy()}
          <p class="text-sm text-muted">{t('compose.first')}</p>
        </div>
      {/if}
    </Form>
  {:else}
    <Loading />
  {/if}
</Screen>
