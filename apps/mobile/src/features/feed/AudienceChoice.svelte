<script lang="ts">
  import Choices from '../../lib/components/Choices.svelte';
  import { t } from '../../lib/i18n';
  import type { PostVisibility } from '../../lib/ipc';

  type Props = {
    value: PostVisibility | undefined;
    label?: string;
    hint?: string;
    error?: string | undefined;
    onchange?: (value: PostVisibility) => void;
  };
  let {
    value = $bindable(),
    label = t('audience.title'),
    hint = '',
    error,
    onchange = () => {},
  }: Props = $props();

  const audiences: PostVisibility[] = ['ONLY_ME', 'FRIENDS', 'CLOSE_FRIENDS'];
  const options = $derived(
    audiences.map((value) => ({ value, label: t(`audience.${value}`), hint: t(`audience.${value}.hint`) })),
  );
</script>

<Choices {label} {options} {hint} {error} {onchange} bind:value />
