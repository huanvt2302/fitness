<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Choices from '../../lib/components/Choices.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import { t } from '../../lib/i18n';
  import type { Language, Theme } from '../../lib/ipc';
  import { settings } from '../../lib/settings.svelte';

  const action = new Action();
  let language = $state(untrack(() => settings.value.language));
  let theme = $state(untrack(() => settings.value.theme));

  // Each language is named in itself, so that people find their own.
  const languages = $derived<{ value: Language; label: string }[]>([
    { value: 'SYSTEM', label: t('settings.language.SYSTEM') },
    { value: 'VI', label: 'Tiếng Việt' },
    { value: 'EN', label: 'English' },
  ]);
  const themes = $derived(
    (['SYSTEM', 'LIGHT', 'DARK'] satisfies Theme[]).map((value) => ({
      value,
      label: t(`settings.theme.${value}`),
    })),
  );

  async function save() {
    if (await action.runLast(() => settings.update({ language, theme })))
      ({ language, theme } = settings.value);
  }
</script>

<ErrorBox error={action.error} />
<Choices
  label={t('settings.language')}
  hint={t('settings.language.note')}
  options={languages}
  bind:value={language}
  onchange={() => void save()}
/>
<Choices label={t('settings.theme')} options={themes} bind:value={theme} onchange={() => void save()} />
