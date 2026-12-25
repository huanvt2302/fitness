<script lang="ts" generics="T extends string">
  /** Two or three views of the same thing. */
  type Props = { label: string; options: { value: T; label: string }[]; value: T };
  let { label, options, value = $bindable() }: Props = $props();
</script>

<div role="group" aria-label={label} class="flex gap-1 rounded-2xl border border-control bg-surface p-1">
  {#each options as option (option.value)}
    <button
      type="button"
      aria-pressed={option.value === value}
      class="min-h-12 min-w-0 flex-1 rounded-xl px-3 {option.value === value
        ? 'bg-accent font-bold text-on-accent'
        : 'font-medium'}"
      onclick={() => (value = option.value)}
    >
      {option.label}
    </button>
  {/each}
</div>
