<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Avatar from '../../lib/components/Avatar.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import SavedNow from '../../lib/components/SavedNow.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { Changes } from '../../lib/changes';
  import { fieldText, isOutdated, isUnclear } from '../../lib/errors';
  import { t } from '../../lib/i18n';
  import { call, commandError, type Post, type PostVisibility } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { postPicture } from '../../lib/pictures';
  import { posts } from '../../lib/posts.svelte';
  import { router } from '../../lib/router.svelte';
  import { groupName } from '../groups/texts';
  import AudienceChoice from './AudienceChoice.svelte';
  import Picture from './Picture.svelte';

  let { id }: { id: string } = $props();

  const loading = new Action();
  const action = new Action();
  /** As the server last described it on this screen. Every change is based on it. */
  let post = $state.raw<Post>();
  let caption = $state('');
  let visibility = $state<PostVisibility>();
  let changes: Changes<{ caption: string }>;
  /** The person chose the audience here. Only then it is sent, because another phone may have changed it. */
  let chosen = false;
  /** The post had changed, so not everything was saved and the person looks at it again. */
  let outdated = $state(false);
  /** The audience had changed too, so the chosen one does not count any more. */
  let again = $state(false);
  /** What the server has, when it is not what the person chose. */
  let other = $state<PostVisibility>();
  const inGroup = $derived({ group: groupName(post?.group?.name) });
  const otherText = $derived(
    other && t('post.edit.otherAudience', { audience: t(`post.audience.${other}`, inGroup) }),
  );

  /** The group of a post never changes. Without a name of a group, its author is not in it any more. */
  const isForGroup = $derived(Boolean(post?.group) || post?.visibility === 'SELECTED_GROUP');
  const audiences = $derived<PostVisibility[]>([
    'ONLY_ME',
    ...(!isForGroup
      ? (['FRIENDS', 'CLOSE_FRIENDS'] as const)
      : post?.group
        ? (['SELECTED_GROUP'] as const)
        : []),
  ]);

  const choiceMissing = $derived(again && !visibility);
  const savedNow = $derived.by(() => {
    if (!outdated || !post?.visibility) return [];
    const words = post.caption ? t('post.edit.saved', { text: post.caption }) : t('post.edit.savedNone');
    return [
      t(`post.audience.${post.visibility}`, inGroup),
      ...((post.caption ?? '') === caption ? [] : [words]),
    ];
  });

  /** The copy on the screen before can be old, and would show another audience than the real one. */
  const load = () =>
    loading.read(async () => {
      post = await posts.load(id);
      caption = post.caption ?? '';
      visibility = post.visibility ?? undefined;
      changes = new Changes({ caption });
    });

  /** What the person changed stays, and the rest follows the server. */
  function follow(now: Post) {
    post = now;
    ({ caption } = changes.follow({ caption: now.caption ?? '' }, { caption }));
  }

  /** The words stay. A chosen audience stays only while nobody changed the one it was based on. */
  async function lookAgain() {
    const seen = post?.privacyRevision;
    follow(await posts.load(id));
    outdated = true;
    if (chosen && post?.privacyRevision === seen) return;
    again = chosen && visibility !== post?.visibility;
    visibility = again ? undefined : (post?.visibility ?? undefined);
    chosen = false;
  }

  /** After a lost answer Rust may have raised the revision. The choice still counts for the audience it was based on. */
  function followRevision() {
    const now = posts.get(id);
    if (post?.visibility && now?.visibility === post.visibility)
      post = { ...post, privacyRevision: now.privacyRevision };
  }

  async function save() {
    if (choiceMissing) return;
    await action.run(async () => {
      const screen = router.screen;
      other = undefined;
      outdated = false;
      again = false;
      const audience = chosen ? (visibility ?? null) : null;
      const { wordsRevision = null, privacyRevision = null } = post ?? {};
      const revisions = { wordsRevision, privacyRevision };
      let saved: Post;
      try {
        saved = await posts.change(
          id,
          call('post_update', { postId: id, ...revisions, ...changes.of({ caption }), visibility: audience }),
        );
      } catch (error) {
        const detail = commandError(error);
        if (isUnclear(detail)) followRevision();
        if (isOutdated(detail)) {
          if (screen !== router.screen) notice.show(t('edit.late'));
          await lookAgain();
        }
        throw error;
      }
      // An audience that is still changing or was not shown here needs no comparison.
      if (!saved.visibility || !visibility || saved.visibility === visibility) {
        await router.close(screen);
        notice.show(t('app.saved'));
        return;
      }
      follow(saved);
      other = saved.visibility;
      // Another phone chose it, and nobody chose anything here.
      if (!chosen) visibility = other;
      if (screen !== router.screen && otherText) notice.show(otherText);
    });
  }

  onMount(() => void load());
</script>

<Screen title={t('post.edit.title')}>
  <ErrorBox
    error={loading.error}
    retry={loading.error?.code === 'NOT_FOUND' ? undefined : load}
    busy={loading.busy}
  />
  {#if post}
    <Form {action} shown={['caption']} onsubmit={save}>
      <SavedNow lines={savedNow} />
      <div class="flex flex-col gap-2 card p-4">
        <div class="flex items-center gap-3">
          <Avatar user={post.author} />
          <p class="min-w-0 font-semibold">{post.author.displayName}</p>
        </div>
        <Field
          label={t('compose.caption')}
          placeholder={t('compose.words')}
          bind:value={caption}
          error={fieldText(action.error, 'caption')}
          bare
        />
        {#each post.media as media (media.mediaId)}
          <div class="overflow-hidden rounded-tile">
            <Picture
              src={postPicture(post.id, media.mediaId)}
              width={media.width}
              height={media.height}
              alt={t('post.picture', { name: post.author.displayName })}
            />
          </div>
        {/each}
      </div>
      <AudienceChoice
        bind:value={visibility}
        {audiences}
        error={choiceMissing ? t('audience.again') : undefined}
        onchange={() => (chosen = true)}
      />
      {#if visibility}
        <p role="status" class="font-semibold">{t(`compose.audience.${visibility}`, inGroup)}</p>
      {:else if !post.visibility}
        <p role="status" class="rounded-tile bg-soft p-4">{t('post.edit.unsure')}</p>
      {/if}
      {#if otherText}<p role="alert" class="rounded-tile bg-danger-soft p-4 text-danger-ink">
          {otherText}
        </p>{/if}
      <Button kind="primary" type="submit" busy={action.busy}>{t('app.save')}</Button>
    </Form>
  {:else if loading.busy}
    <Loading />
  {/if}
</Screen>
