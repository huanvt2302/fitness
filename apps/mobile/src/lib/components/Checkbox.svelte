<script lang="ts">
  import FieldNote from './FieldNote.svelte';

  type Props = { label: string; checked: boolean; error?: string | undefined };
  let { label, checked = $bindable(), error }: Props = $props();
  const id = $props.id();
</script>

<div class="flex flex-col gap-1">
  <label class="flex min-h-12 items-center gap-3 py-1">
    <input
      type="checkbox"
      class="size-6 shrink-0 accent-accent"
      bind:checked
      aria-invalid={error ? 'true' : undefined}
      aria-describedby={error ? `${id}-error` : undefined}
    />
    <span class="min-w-0">{label}</span>
  </label>
  <FieldNote {id} {error} />
</div>
