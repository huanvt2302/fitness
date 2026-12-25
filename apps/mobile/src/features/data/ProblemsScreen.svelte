<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { Source } from '../../lib/fitness.svelte';
  import { formatTime, t, type MessageKey } from '../../lib/i18n';
  import { call } from '../../lib/ipc';

  const source = new Source(() => call('problem_list'));
  const action = new Action();
  let list = $state<HTMLElement>();
  let result = $state<MessageKey>();

  async function copy() {
    if (!list) return;
    try {
      await navigator.clipboard.writeText(list.innerText);
      result = 'problems.copied';
    } catch {
      getSelection()?.selectAllChildren(list);
      result = 'problems.selected';
    }
  }

  const clear = () =>
    action.run(async () => {
      result = undefined;
      await call('problem_clear');
      await source.reload();
    });
</script>

<Screen title={t('problems.title')}>
  <p>{t('problems.what')}</p>
  <ErrorBox error={action.error} />
  <Loaded {source}>
    {#snippet children(problems)}
      {#if problems.length}
        <ul bind:this={list} class="flex flex-col gap-3">
          {#each problems as problem, index (index)}
            <li class="rounded-2xl border border-line bg-surface p-4">
              <p class="font-semibold">{formatTime(problem.atMs)}</p>
              <p class="text-muted">
                {t(`problems.source.${problem.source}`)} · {t('app.version')}
                {problem.appVersion}
              </p>
              <p class="font-mono text-sm break-all">{problem.place}</p>
            </li>
          {/each}
        </ul>
        <p role="status">{result ? t(result) : ''}</p>
        <Button onclick={copy}>{t('problems.copy')}</Button>
        <Button kind="danger" busy={action.busy} onclick={clear}>{t('problems.clear')}</Button>
      {:else}
        <Empty text={t('problems.empty')} />
      {/if}
    {/snippet}
  </Loaded>
</Screen>
