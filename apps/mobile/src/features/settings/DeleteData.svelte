<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { posts } from '../../lib/posts.svelte';
  import { router } from '../../lib/router.svelte';
  import { session } from '../../lib/session.svelte';

  let { what }: { what: 'content' | 'account' } = $props();

  const action = new Action();
  let nothing = $state(false);
  const refused = $derived(action.error?.code === 'UNAUTHENTICATED' ? t('delete.refused') : undefined);

  async function confirm() {
    const text = what === 'account' ? [t('delete.account.phone'), t('delete.final')] : [t('delete.final')];
    if (await router.confirm(t(`delete.${what}.ask`), text, t(`delete.${what}.confirm`))) await erase();
  }

  const erase = () =>
    action.run(async () => {
      nothing = false;
      const screen = router.screen;
      const done = await call(what === 'account' ? 'account_delete' : 'account_delete_content');
      // The person closed Google's sheet, so nothing was sent.
      nothing = !done;
      if (!done) return;
      if (what === 'account') await session.enter('SIGNED_OUT');
      else {
        posts.reset();
        await router.close(screen);
      }
      notice.show(t(`delete.${what}.done`));
    });
</script>

<Screen title={t(`delete.${what}`)}>
  <Section title={t('delete.gone')}><p>{t(`delete.${what}.gone`)}</p></Section>
  {#if what === 'account'}
    <p class="rounded-2xl border-2 border-danger p-4 font-semibold">{t('delete.account.phone')}</p>
  {/if}
  <Section title={t('delete.stays')}><p>{t(`delete.${what}.stays`)}</p></Section>
  <p class="font-semibold">{t('delete.final')}</p>
  <p>{t('delete.google')}</p>
  <ErrorBox error={action.error} text={refused} />
  <p role="status">{nothing ? t('delete.nothing') : ''}</p>
  <Button kind="danger" busy={action.busy} onclick={confirm}>{t(`delete.${what}.confirm`)}</Button>
</Screen>
