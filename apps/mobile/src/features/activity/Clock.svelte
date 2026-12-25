<script lang="ts">
  import type { Timed } from './open';
  import { clock } from '../../lib/values';

  /** Counts on this page between two answers of Rust. TalkBack does not read each second. */
  let { session, readAt }: Timed = $props();
  let now = $state(performance.now());
  $effect(() => {
    const timer = setInterval(() => (now = performance.now()), 500);
    return () => clearInterval(timer);
  });
  const since = $derived(session.state === 'RECORDING' ? Math.max(0, now - readAt) : 0);
</script>

<span role="timer" aria-live="off" class="tabular-nums">{clock(session.activeMs + since)}</span>
