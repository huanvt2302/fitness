<script lang="ts">
  let { size = 72 }: { size?: number } = $props();
</script>

<!-- Two open rings that hold each other: a circle of friends and a lap of a track. -->
<svg
  width={size}
  height={size}
  viewBox="0 0 72 72"
  fill="none"
  stroke-width="7"
  stroke-linecap="round"
  aria-hidden="true"
>
  <path d="M46 20a20 20 0 1 0 0 32" class="stroke-accent" />
  <path d="M38 44a13 13 0 1 0 0-16" class="stroke-ink" />
</svg>
