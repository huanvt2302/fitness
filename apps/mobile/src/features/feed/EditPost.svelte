<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Loading from '../../lib/components/Loading.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { Changes } from '../../lib/changes';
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
  let changes: Changes<{ caption: string }>;
  /** The person chose the audience here. */
  let chosen = false;
  let tried = false;
  /** What the server has, when it is not what the person chose. */
  let other = $state<PostVisibility>();
  const otherText = $derived(
    other && t('post.edit.otherAudience', { audience: t(`post.audience.${other}`) }),
  );

  /** The copy on the screen before can be old, and would show another audience than the real one. */
  const load = () =>
    loading.read(async () => {
      post = await posts.load(id);
      caption = post.caption ?? '';
      visibility = post.visibility ?? undefined;
      changes = new Changes({ caption });
    });

  /** After a lost answer the server may have another audience than the one read here, so it is always named. */
  const save = () =>
    action.run(async () => {
      const screen = router.screen;
      other = undefined;
      const audience = chosen || tried ? (visibility ?? null) : null;
      tried = true;
      const request = { postId: id, ...changes.of({ caption }), visibility: audience };
      const saved = (await posts.change(id, call('post_update', request))).visibility ?? undefined;
      if (saved === visibility) {
        await router.close(screen);
        notice.show(t('app.saved'));
        return;
      }
      other = saved;
      // Another phone chose it, and nobody chose anything here.
      if (!chosen && !audience) visibility = saved;
      if (screen !== router.screen && otherText) notice.show(otherText);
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
      <AudienceChoice bind:value={visibility} onchange={() => (chosen = true)} />
      {#if visibility}<p role="status" class="font-semibold">{t(`compose.audience.${visibility}`)}</p>{/if}
      {#if otherText}<p role="alert" class="rounded-2xl bg-danger-soft p-4 text-danger-ink">
          {otherText}
        </p>{/if}
      <Button kind="primary" type="submit" busy={action.busy}>{t('app.save')}</Button>
    </Form>
  {:else if loading.busy}
    <Loading />
  {/if}
</Screen>
