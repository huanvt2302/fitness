<script lang="ts">
  import Icon from './Icon.svelte';

  let { id, hint, error }: { id: string; hint?: string | undefined; error?: string | undefined } = $props();
</script>

{#if hint}<p id="{id}-hint" class="text-sm text-muted">{hint}</p>{/if}
{#if error}
  <p id="{id}-error" class="flex gap-1.5 text-sm font-semibold text-danger-ink">
    <Icon name="alert" size={18} /><span class="min-w-0">{error}</span>
  </p>
{/if}
