<script lang="ts">
  import { onMount } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import { type IconName } from '../../lib/components/Icon.svelte';
  import IconTile from '../../lib/components/IconTile.svelte';
  import Logo from '../../lib/components/Logo.svelte';
  import { hasField } from '../../lib/errors';
  import { t, type MessageKey } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { session } from '../../lib/session.svelte';
  import GoogleButton from './GoogleButton.svelte';

  const action = new Action();
  let heading: HTMLElement;

  const points: { icon: IconName; text: MessageKey }[] = [
    { icon: 'lock', text: 'auth.point.private' },
    { icon: 'friends', text: 'auth.point.friends' },
    { icon: 'activity', text: 'auth.point.phone' },
  ];

  const signIn = () =>
    action.run(async () => {
      const state = await call('auth_sign_in_google');
      // Nothing: the person closed Google's sheet, so the screen stays as it is.
      if (state) await session.enter(state);
    });

  /** The usual texts are for people who are signed in. */
  const errorText = $derived.by(() => {
    if (action.error?.code === 'UNAUTHENTICATED') return t('auth.refused');
    return action.error && hasField(action.error, 'run', 'unfinished') ? t('auth.otherRun') : undefined;
  });

  onMount(() => heading.focus({ preventScroll: true }));
</script>

<main class="mx-auto flex w-full max-w-lg flex-1 flex-col justify-center gap-8 px-5 py-8">
  <div class="flex flex-col gap-3">
    <span class="flex size-28 items-center justify-center glow"><Logo /></span>
    <h1 bind:this={heading} tabindex="-1" class="text-4xl font-bold tracking-tight outline-none">
      Fitness<wbr />Circle
    </h1>
    <p class="text-lg text-muted">{t('auth.tagline')}</p>
  </div>
  <ul class="flex flex-col gap-4 card p-5">
    {#each points as point (point.text)}
      <li class="flex items-center gap-3">
        <IconTile name={point.icon} />
        <span class="min-w-0">{t(point.text)}</span>
      </li>
    {/each}
  </ul>
  <div class="flex flex-col gap-3">
    <ErrorBox error={action.error} text={errorText} />
    <GoogleButton busy={action.busy} onclick={() => void signIn()} />
    <p class="text-center text-sm text-muted">{t('auth.stored')}</p>
    <div class="flex flex-wrap justify-center">
      <Button kind="quiet" onclick={() => router.push({ name: 'appearance' })}>{t('auth.appearance')}</Button>
      <Button kind="quiet" onclick={() => router.push({ name: 'terms' })}>{t('auth.terms')}</Button>
      <Button kind="quiet" onclick={() => router.push({ name: 'problems' })}>{t('problems.title')}</Button>
    </div>
  </div>
</main>
