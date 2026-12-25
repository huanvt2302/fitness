<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { Source } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call, type PhoneMaker } from '../../lib/ipc';

  const NAMES: [PhoneMaker, string][] = [
    ['SAMSUNG', 'Samsung'],
    ['XIAOMI', 'Xiaomi, Redmi, POCO'],
    ['OPPO', 'OPPO, realme, OnePlus'],
    ['VIVO', 'vivo'],
    ['HUAWEI', 'HUAWEI, HONOR'],
  ];
  const source = new Source(() => call('run_check'));
  const action = new Action();
  const open = () => action.run(async () => void (await call('phone_page_open', { page: 'APP' })));
</script>

<Screen title={t('run.battery')}>
  <Loaded {source}>
    {#snippet children({ maker })}
      <p>{t(`run.battery.${maker}`)}</p>
      <p class="text-sm text-muted">{t('run.battery.note')}</p>
      <ErrorBox error={action.error} />
      <Button kind="primary" busy={action.busy} onclick={open}>{t('run.openApp')}</Button>
      <details class="rounded-2xl border border-line bg-surface p-4">
        <summary class="flex min-h-12 items-center font-medium">{t('run.battery.other')}</summary>
        <dl class="flex flex-col gap-3">
          {#each NAMES.filter(([other]) => other !== maker) as [other, name] (other)}
            <div>
              <dt class="font-semibold">{name}</dt>
              <dd>{t(`run.battery.${other}`)}</dd>
            </div>
          {/each}
        </dl>
      </details>
    {/snippet}
  </Loaded>
</Screen>
