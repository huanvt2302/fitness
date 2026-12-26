<script lang="ts">
  import Icon, { type IconName } from './Icon.svelte';

  let { name }: { name: IconName } = $props();
</script>

<span
  class="flex size-10 shrink-0 items-center justify-center rounded-[0.875rem] bg-accent-soft text-accent-ink"
>
  <Icon {name} size={22} />
</span>
