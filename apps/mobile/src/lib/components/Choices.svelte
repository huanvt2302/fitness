<script lang="ts" generics="T extends string">
  import FieldNote from './FieldNote.svelte';

  type Option = { value: T; label: string; hint?: string };
  type Props = {
    label: string;
    options: Option[];
    value: T | undefined;
    hint?: string;
    error?: string | undefined;
    onchange?: (value: T) => void;
  };
  let { label, options, value = $bindable(), hint, error, onchange }: Props = $props();
  const id = $props.id();
</script>

<fieldset
  class="flex min-w-0 flex-col gap-2"
  aria-describedby={[hint && `${id}-hint`, error && `${id}-error`].filter(Boolean).join(' ') || undefined}
>
  <legend class="mb-1.5 font-semibold">{label}</legend>
  <FieldNote {id} {hint} {error} />
  <div class="flex flex-col overflow-hidden rounded-2xl border border-control bg-surface">
    {#each options as option (option.value)}
      <label
        class="flex min-h-12 items-start gap-3 border-b border-line px-4 py-3 last:border-b-0 has-checked:bg-accent-soft"
      >
        <input
          type="radio"
          name={id}
          class="mt-0.5 size-5 shrink-0 accent-accent"
          value={option.value}
          bind:group={value}
          onchange={() => onchange?.(option.value)}
          data-invalid={error ? '' : undefined}
          aria-labelledby="{id}-{option.value}-label"
          aria-describedby={option.hint ? `${id}-${option.value}` : undefined}
        />
        <span class="min-w-0">
          <span id="{id}-{option.value}-label" class="block font-medium">{option.label}</span>
          {#if option.hint}
            <span id="{id}-{option.value}" class="block text-sm text-muted">{option.hint}</span>
          {/if}
        </span>
      </label>
    {/each}
  </div>
</fieldset>
