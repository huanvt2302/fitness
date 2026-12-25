<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { fieldText } from '../../lib/errors';
  import { t } from '../../lib/i18n';
  import { call, type Post, type PostVisibility } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { posts } from '../../lib/posts.svelte';
  import { router } from '../../lib/router.svelte';
  import AudienceChoice from './AudienceChoice.svelte';

  let { id }: { id: string } = $props();

  const loading = new Action();
  const action = new Action();
  let post = $state.raw<Post>();
  let caption = $state('');
  let visibility = $state<PostVisibility>();

  /** The copy on the screen before can be old, and would show another audience than the real one. */
  const load = () =>
    loading.run(async () => {
      post = await posts.load(id);
      caption = post.caption ?? '';
      visibility = post.visibility ?? undefined;
    });

  /** Sends only what the person changed here. Another phone may have changed the rest. */
  const save = () =>
    action.run(async () => {
      const screen = router.screen;
      const request = {
        postId: id,
        caption: caption === (post?.caption ?? '') ? null : caption,
        visibility: visibility === post?.visibility ? null : (visibility ?? null),
      };
      await posts.change(call('post_update', request));
      await router.close(screen);
      notice.show(t('app.saved'));
    });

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
      <Field
        label={t('compose.caption')}
        bind:value={caption}
        error={fieldText(action.error, 'caption')}
        multiline
      />
      <AudienceChoice bind:value={visibility} />
      {#if visibility}<p role="status" class="font-semibold">{t(`compose.audience.${visibility}`)}</p>{/if}
      <Button kind="primary" type="submit" busy={action.busy}>{t('app.save')}</Button>
    </Form>
  {:else if loading.busy}
    <Loading />
  {/if}
</Screen>
