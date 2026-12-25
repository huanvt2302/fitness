import { SvelteMap, SvelteSet } from 'svelte/reactivity';

import { call, type PendingPost, type Post } from './ipc';

/** What every open screen knows about posts, so that a change on one screen shows on the others. */
class Posts {
  /** Lists read again when this changes. */
  version = $state(0);
  pending = $state.raw<PendingPost[]>([]);
  #latest = new SvelteMap<string, Post>();
  #removed = new SvelteSet<string>();
  #hidden = new SvelteSet<string>();

  sending = $derived(this.pending.some((post) => post.state === 'WAITING' || post.state === 'UPLOADING'));

  changed = () => void this.version++;

  /** A copy saved on the phone never replaces what the server said later. */
  keepSaved(post: Post) {
    if (!this.#latest.has(post.id) && !this.#removed.has(post.id)) this.#latest.set(post.id, post);
  }

  keep(post: Post) {
    this.#latest.set(post.id, post);
    this.#removed.delete(post.id);
  }

  get(id: string): Post | undefined {
    return this.#removed.has(id) ? undefined : this.#latest.get(id);
  }

  remove(id: string) {
    this.#removed.add(id);
    this.#latest.delete(id);
  }

  /** Hiding affects the feed only. */
  hide(id: string, on: boolean) {
    if (on) this.#hidden.add(id);
    else this.#hidden.delete(id);
  }

  visible(list: Post[], inFeed: boolean): Post[] {
    return list
      .filter(({ id }) => !this.#removed.has(id) && !(inFeed && this.#hidden.has(id)))
      .map((post) => this.#latest.get(post.id) ?? post);
  }

  /** Answers with the IDs of posts that are not waiting any more. */
  async loadPending(): Promise<string[]> {
    const before = this.pending;
    const now = (await call('post_pending')).filter((post) => post.state !== 'PUBLISHED');
    this.pending = now;
    return before.map((post) => post.postId).filter((id) => !now.some((post) => post.postId === id));
  }

  setPending(post: PendingPost) {
    this.pending = [...this.pending.filter((item) => item.postId !== post.postId), post];
  }

  dropPending(id: string) {
    this.pending = this.pending.filter((item) => item.postId !== id);
  }

  reset() {
    this.pending = [];
    this.#latest.clear();
    this.#removed.clear();
    this.#hidden.clear();
    this.changed();
  }
}

export const posts = new Posts();
