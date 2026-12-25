import { SvelteMap, SvelteSet } from 'svelte/reactivity';

import { isOutdated, isUnclear } from './errors';
import { call, commandError, type PendingPost, type Post } from './ipc';

/** What every open screen knows about posts, so that a change on one screen shows on the others. */
class Posts {
  /** Lists read again when this changes. */
  version = $state(0);
  pending = $state.raw<PendingPost[]>([]);
  /** Counts the changes of unsent posts that Rust reported. The feed reads them again. */
  reports = $state(0);
  /** Counts the times that unsent posts were published. Lists read again when this changes too. */
  published = $state(0);
  #latest = new SvelteMap<string, Post>();
  #removed = new SvelteSet<string>();
  /** Posts with a change whose answer was lost, until the server says what they are now. */
  #unsure = new SvelteSet<string>();
  #hidden = new SvelteSet<string>();
  #clock = 0;
  /** When the question was asked whose answer is known of a post, or when the post changed here. */
  #known = new Map<string, number>();

  changed = () => void this.version++;
  pendingChanged = () => void this.reports++;

  /** A copy saved on the phone never replaces what the server said later. */
  keepSaved(post: Post) {
    if (!this.#latest.has(post.id) && !this.#removed.has(post.id)) this.#latest.set(post.id, post);
  }

  /** The time of a question to the server, for `keep`. */
  ask = () => ++this.#clock;

  /** An answer can arrive late. It never replaces what was asked or changed after its question. */
  keep(post: Post, asked: number) {
    if (asked < (this.#known.get(post.id) ?? 0)) return;
    this.#known.set(post.id, asked);
    this.#latest.set(post.id, post);
    this.#removed.delete(post.id);
    this.#unsure.delete(post.id);
  }

  async load(postId: string): Promise<Post> {
    const asked = this.ask();
    const post = await call('post_get', { postId });
    this.keep(post, asked);
    return post;
  }

  /** Shows the answer to a change at once. After a lost one the post is read, after an outdated one not. */
  async change(id: string, command: Promise<Post>): Promise<Post> {
    const asked = this.ask();
    const post = await command.catch(async (error: unknown) => {
      const detail = commandError(error);
      if (isUnclear(detail) || isOutdated(detail)) this.#doubt(id);
      if (isUnclear(detail)) await this.load(id).catch(() => undefined);
      throw error;
    });
    const crossed = asked < (this.#known.get(post.id) ?? 0);
    this.keep(post, this.ask());
    // What was learned in the meantime can be newer than the answer.
    if (crossed) {
      this.#doubt(id);
      this.changed();
    }
    return post;
  }

  isUnsure = (id: string) => this.#unsure.has(id);

  #doubt(id: string) {
    this.#known.set(id, this.ask());
    this.#unsure.add(id);
  }

  get(id: string): Post | undefined {
    return this.#removed.has(id) ? undefined : this.#latest.get(id);
  }

  /** Until a later question finds the post again. */
  remove(id: string) {
    this.#known.set(id, this.ask());
    this.#removed.add(id);
    this.#unsure.delete(id);
    this.#latest.delete(id);
  }

  removeBy(authorId: string) {
    for (const { id, author } of [...this.#latest.values()]) if (author.id === authorId) this.remove(id);
  }

  isGone = (id: string) => this.#removed.has(id);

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
    const gone = before.map((post) => post.postId).filter((id) => !now.some((post) => post.postId === id));
    if (gone.length) this.published++;
    return gone;
  }

  /** Shows the answer of a command at once. */
  async setPending(command: Promise<PendingPost>) {
    const before = this.reports;
    const post = await command;
    this.pending = [...this.pending.filter((item) => item.postId !== post.postId), post];
    // A change reported in the meantime can be newer than the answer.
    if (this.reports !== before) this.pendingChanged();
  }

  dropPending(id: string) {
    this.pending = this.pending.filter((item) => item.postId !== id);
  }

  reset() {
    this.pending = [];
    this.#latest.clear();
    this.#removed.clear();
    this.#unsure.clear();
    this.#hidden.clear();
    this.changed();
  }
}

export const posts = new Posts();
