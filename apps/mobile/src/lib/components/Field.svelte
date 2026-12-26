<script lang="ts">
  import { getContext } from 'svelte';
  import type { HTMLInputAttributes } from 'svelte/elements';

  import FieldNote from './FieldNote.svelte';

  type Props = Pick<
    HTMLInputAttributes,
    'type' | 'autocomplete' | 'autocapitalize' | 'enterkeyhint' | 'inputmode'
  > & {
    label: string;
    value: string;
    hint?: string;
    error?: string | undefined;
    multiline?: boolean;
    /** Names, codes and other text that a spelling check would only disturb. */
    plain?: boolean;
  };
  let {
    label,
    value = $bindable(),
    hint,
    error,
    multiline = false,
    plain = false,
    type = 'text',
    ...rest
  }: Props = $props();

  const id = $props.id();
  const isBusy = getContext<(() => boolean) | undefined>('form-busy');
  const described = $derived([hint && `${id}-hint`, error && `${id}-error`].filter(Boolean).join(' '));
  const box = $derived(
    `w-full min-w-0 rounded-control border bg-surface px-4 py-3 text-ink ${error ? 'border-2 border-danger' : 'border-control'}`,
  );
  const shared = $derived({
    id,
    readonly: isBusy?.() ?? false,
    'aria-invalid': error ? (true as const) : undefined,
    'aria-describedby': described || undefined,
    ...(plain ? { spellcheck: false, autocapitalize: 'none' as const } : {}),
  });
</script>

<div class="flex flex-col gap-1.5">
  <label for={id} class="font-medium">{label}</label>
  {#if multiline}
    <textarea class="{box} min-h-28" rows="4" bind:value {...shared}></textarea>
  {:else}
    <input class="{box} min-h-12" {type} bind:value {...shared} {...rest} />
  {/if}
  <FieldNote {id} {hint} {error} />
</div>
