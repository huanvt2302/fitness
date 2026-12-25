<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { fieldText } from '../../lib/errors';
  import { t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { posts } from '../../lib/posts.svelte';
  import { router } from '../../lib/router.svelte';
  import AudienceChoice from './AudienceChoice.svelte';

  /** Opens only from the menu of a post that is on the screen, so the post is known. */
  let { id }: { id: string } = $props();

  const action = new Action();
  const post = untrack(() => posts.get(id));
  let caption = $state(post?.caption ?? '');
  let visibility = $state(post?.visibility ?? undefined);

  const save = () =>
    action.run(async () => {
      posts.keep(await call('post_update', { postId: id, caption, visibility: visibility ?? null }));
      await router.back();
      notice.show(t('app.saved'));
    });
</script>

<Screen title={t('post.edit.title')}>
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
</Screen>
