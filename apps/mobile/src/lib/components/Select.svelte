<script lang="ts" generics="T extends string">
  import FieldNote from './FieldNote.svelte';

  type Props = {
    label: string;
    options: { value: T; label: string }[];
    value: T;
    hint?: string;
    error?: string | undefined;
  };
  let { label, options, value = $bindable(), hint, error }: Props = $props();
  const id = $props.id();
</script>

<div class="flex flex-col gap-1.5">
  <label for={id} class="font-medium">{label}</label>
  <select
    {id}
    class="min-h-12 w-full min-w-0 rounded-control border bg-surface px-4 py-3 text-ink {error
      ? 'border-2 border-danger'
      : 'border-control'}"
    bind:value
    aria-invalid={error ? true : undefined}
    aria-describedby={[hint && `${id}-hint`, error && `${id}-error`].filter(Boolean).join(' ') || undefined}
  >
    {#each options as option (option.value)}<option value={option.value}>{option.label}</option>{/each}
  </select>
  <FieldNote {id} {hint} {error} />
</div>
