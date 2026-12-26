<script lang="ts" generics="T extends string">
  import FieldNote from './FieldNote.svelte';
  import Icon from './Icon.svelte';

  type Option = { value: T; label: string };
  /** Several short choices. */
  type Props = { label: string; options: Option[]; value: T[]; hint?: string };
  let { label, options, value = $bindable(), hint }: Props = $props();
  const id = $props.id();
</script>

<fieldset class="flex min-w-0 flex-col" aria-describedby={hint ? `${id}-hint` : undefined}>
  <legend class="mb-1.5 font-medium">{label}</legend>
  <FieldNote {id} {hint} />
  <div class="flex flex-wrap gap-2 pt-2">
    {#each options as option (option.value)}
      <label
        class="relative flex min-h-12 press items-center gap-1.5 rounded-full border border-control bg-surface px-5 py-2 font-medium has-checked:border-transparent has-checked:bg-primary has-checked:text-on-primary has-focus-visible:outline-3 has-focus-visible:outline-offset-2 has-focus-visible:outline-accent"
      >
        <input
          type="checkbox"
          class="absolute inset-0 size-full opacity-0"
          value={option.value}
          bind:group={value}
        />
        {#if value.includes(option.value)}<Icon name="done" size={18} />{/if}
        {option.label}
      </label>
    {/each}
  </div>
</fieldset>
