import type { Draft } from '../../lib/draft.svelte';
import { me } from '../../lib/me.svelte';
import { posts } from '../../lib/posts.svelte';

/** Without a picture, the one of the profile is removed. */
export async function savePicture(draft?: Draft) {
  await me.setAvatar(draft?.picture?.draftId ?? null);
  draft?.discard();
  // Open lists of one's own posts still name the old picture.
  posts.changed();
}
