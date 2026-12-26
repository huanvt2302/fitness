import { untrack } from 'svelte';

import { posts } from '../../lib/posts.svelte';
import { router } from '../../lib/router.svelte';

/**
 * A list outside the feed shows a photo as soon as it is published. The feed reads the unsent posts itself, but it is
 * not always open below. A failure is shown there.
 */
export function followUnsent() {
  $effect(() => {
    void posts.reports;
    untrack(() => {
      if (router.stack.some(({ route }) => route.name === 'feed')) return;
      void posts.loadPending().catch(() => undefined);
    });
  });
}
