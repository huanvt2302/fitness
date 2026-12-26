<script lang="ts">
  import { weekdayName } from '../i18n';
  import FieldNote from './FieldNote.svelte';

  /** 1 is Monday. The order of `value` is the one in which the days were chosen. */
  type Props = { label: string; value: number[]; hint?: string; error?: string | undefined };
  let { label, value = $bindable(), hint, error }: Props = $props();
  const id = $props.id();
</script>

<fieldset
  class="flex flex-col"
  aria-describedby={[hint && `${id}-hint`, error && `${id}-error`].filter(Boolean).join(' ') || undefined}
>
  <legend class="mb-1.5 font-semibold">{label}</legend>
  {#each [1, 2, 3, 4, 5, 6, 7] as day (day)}
    <label class="flex min-h-12 items-center gap-3">
      <input
        type="checkbox"
        class="size-6 shrink-0 accent-accent"
        value={day}
        bind:group={value}
        data-invalid={error ? '' : undefined}
      />
      <span>{weekdayName(day)}</span>
    </label>
  {/each}
  <FieldNote {id} {hint} {error} />
</fieldset>
