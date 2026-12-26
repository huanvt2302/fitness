<script lang="ts">
  import LinkRows from '../../lib/components/LinkRows.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { Source } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call } from '../../lib/ipc';
  import { rows } from './rows';
  import { STEPS } from './steps';

  const source = new Source(() => call('personal_get'));
</script>

<Screen title={t('personal.title')}>
  <p class="text-muted">{t('personal.private')}</p>
  <Loaded {source}>
    {#snippet children({ profile })}
      <LinkRows rows={rows(STEPS, profile)} />
      <LinkRows
        rows={[
          { label: t('program.title'), note: t('program.note'), icon: 'list', route: { name: 'programs' } },
        ]}
      />
      <p class="text-sm text-muted">{t('personal.applies')}</p>
    {/snippet}
  </Loaded>
</Screen>
