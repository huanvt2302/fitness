<script lang="ts">
  import { run } from '../../lib/run.svelte';
  import { clock } from '../../lib/values';

  $effect(run.tick);
</script>

<!-- TalkBack does not read each second. -->
<span role="timer" aria-live="off" class="tabular-nums">{clock(run.activeMs)}</span>
