<script lang="ts">
  type Props = {
    label: string;
    hint: string;
    /** Nothing while the value is not known. The screen says so in words, and the switch does not move. */
    on: boolean | undefined;
    busy: boolean;
    onchange: (on: boolean) => void;
  };
  let { label, hint, on, busy, onchange }: Props = $props();
  const id = $props.id();
</script>

<!-- A button, not a checkbox: it moves only after the server has confirmed the new value. -->
<button
  type="button"
  role={on === undefined ? undefined : 'switch'}
  aria-checked={on}
  aria-disabled={busy || on === undefined || undefined}
  aria-labelledby="{id}-label"
  aria-describedby="{id}-hint"
  class="flex min-h-12 w-full items-center gap-4 rounded-2xl border border-control bg-surface px-4 py-3 text-left"
  onclick={() => !busy && on !== undefined && onchange(!on)}
>
  <span class="min-w-0 flex-1">
    <span id="{id}-label" class="block font-medium">{label}</span>
    <span id="{id}-hint" class="block text-sm text-muted">{hint}</span>
  </span>
  <span
    class="flex h-7 w-12 shrink-0 items-center rounded-full border-2 p-0.5 {on
      ? 'justify-end border-accent bg-accent'
      : on === undefined
        ? 'justify-center border-dashed border-control'
        : 'justify-start border-control'} {busy ? 'animate-pulse' : ''}"
  >
    <span class="size-5 rounded-full {on ? 'bg-on-accent' : 'bg-control'}"></span>
  </span>
</button>
