<script lang="ts" generics="T extends string">
  import type { IconName } from './Icon.svelte';
  import Icon from './Icon.svelte';
  import IconTile from './IconTile.svelte';

  type Option = { value: T; label: string; hint?: string; icon?: IconName };
  type Props = {
    label: string;
    options: Option[];
    /** The chosen ones, in the order in which they were chosen. */
    value: T[];
    /** Choosing one lets go of the other. */
    single?: boolean;
    /** Says so on the first of several chosen ones. */
    first?: string;
  };
  let { label, options, value = $bindable(), single = false, first }: Props = $props();
  const id = $props.id();

  function toggle(option: T, on: boolean) {
    const others = value.filter((one) => one !== option);
    value = single ? (on ? [option] : value) : on ? [...others, option] : others;
  }
</script>

<!-- Real inputs, so TalkBack and a keyboard work as in every form. The card is their label. -->
<fieldset class="min-w-0">
  <legend class="mb-3 font-medium">{label}</legend>
  <div class="grid grid-cols-[repeat(auto-fit,minmax(min(100%,9.5rem),1fr))] gap-3">
    {#each options as option (option.value)}
      {const chosen = $derived(value.includes(option.value))}
      <label
        class="relative flex min-h-24 press flex-col gap-3 rounded-card border-2 bg-surface p-4 shadow-card has-focus-visible:outline-3 has-focus-visible:outline-offset-2 has-focus-visible:outline-accent {chosen
          ? 'border-accent'
          : 'border-transparent'}"
      >
        <input
          type={single ? 'radio' : 'checkbox'}
          name={id}
          class="absolute inset-0 size-full opacity-0"
          checked={chosen}
          onchange={(event) => toggle(option.value, event.currentTarget.checked)}
          aria-labelledby="{id}-{option.value}"
          aria-describedby={option.hint || (first && value[0] === option.value)
            ? `${id}-${option.value}-hint`
            : undefined}
        />
        <span class="flex items-start justify-between gap-2">
          {#if option.icon}<IconTile name={option.icon} />{/if}
          <span
            class="flex size-6 shrink-0 items-center justify-center rounded-full {chosen
              ? 'bg-accent text-on-accent'
              : 'border border-control'}"
          >
            {#if chosen}<Icon name="done" size={16} />{/if}
          </span>
        </span>
        <span class="min-w-0">
          <span id="{id}-{option.value}" class="block font-semibold">{option.label}</span>
          <span id="{id}-{option.value}-hint" class="block text-sm text-muted">
            {first && value.length > 1 && value[0] === option.value ? first : (option.hint ?? '')}
          </span>
        </span>
      </label>
    {/each}
  </div>
</fieldset>
