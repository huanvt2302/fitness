<script lang="ts">
  /** Over the open keyboard Android moves the page without scrolling it, and takes fixed elements along. */
  let moved = $state(0);
  $effect(() => {
    const view = window.visualViewport;
    const follow = () => (moved = view?.offsetTop ?? 0);
    view?.addEventListener('scroll', follow);
    view?.addEventListener('resize', follow);
    return () => {
      view?.removeEventListener('scroll', follow);
      view?.removeEventListener('resize', follow);
    };
  });
</script>

<!-- Keeps the text behind the clock and battery of the phone readable while the page scrolls. -->
<div
  class="fixed inset-x-0 top-0 z-20 bg-ground"
  style:height="env(safe-area-inset-top)"
  style:transform="translateY({moved}px)"
></div>
