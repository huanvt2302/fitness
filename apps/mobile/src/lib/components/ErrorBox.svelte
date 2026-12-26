<script lang="ts">
  import { describe } from '../errors';
  import { t } from '../i18n';
  import type { IpcError } from '../ipc';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';

  type Props = {
    error: IpcError | undefined;
    /** Fields that show their own text. */
    shown?: string[];
    /** Replaces the general text. */
    text?: string | undefined;
    retry?: (() => unknown) | undefined;
    busy?: boolean;
  };
  let { error, shown = [], text, retry, busy = false }: Props = $props();
</script>

{#if error}
  <div role="alert" tabindex="-1" class="flex flex-col gap-3 rounded-tile bg-danger-soft p-4 text-danger-ink">
    <p class="flex gap-2">
      <Icon name="alert" /><span class="min-w-0">{text ?? describe(error, shown)}</span>
    </p>
    {#if retry}<Button {busy} onclick={() => void retry()}>{t('app.retry')}</Button>{/if}
  </div>
{/if}
