import { commandError, type IpcError, type Page } from './ipc';
import { session } from './session.svelte';

/** A list that is read in pages. Items stay visible while it is read again. */
export class Pager<T> {
  items = $state.raw<T[]>([]);
  cursor = $state<string | null>(null);
  loaded = $state(false);
  busy = $state(false);
  error = $state.raw<IpcError>();
  /** Only the answer to the newest question is used. */
  #turn = 0;
  #failed: string | null = null;

  constructor(
    private readonly read: (cursor: string | null) => Promise<Page<T>>,
    private readonly key: (item: T) => string,
  ) {}

  /** The first page could not be read again, so the items are from before. */
  get stale(): boolean {
    return this.loaded && this.error !== undefined && this.#failed === null;
  }

  reload = () => this.#load(null);

  next = async () => {
    if (!this.busy && this.cursor) await this.#load(this.cursor);
  };

  /** Asks again for the page that failed, which can be the first one while more are shown. */
  retry = () => this.#load(this.#failed);

  async #load(cursor: string | null): Promise<void> {
    const turn = ++this.#turn;
    this.busy = true;
    this.error = undefined;
    try {
      const page = await this.read(cursor);
      if (turn !== this.#turn) return;
      this.items = cursor ? this.#join(page.items) : page.items;
      this.cursor = page.nextCursor;
      this.loaded = true;
    } catch (error) {
      if (turn === this.#turn) await this.#fail(commandError(error), cursor);
    } finally {
      if (turn === this.#turn) this.busy = false;
    }
  }

  async #fail(detail: IpcError, cursor: string | null) {
    // The server refuses an old position, so the list starts again.
    if (cursor && detail.code === 'VALIDATION') return this.#load(null);
    this.#failed = cursor;
    if (!(await session.endedBy(detail))) this.error = detail;
  }

  #join(more: T[]): T[] {
    const known = this.items.map(this.key);
    return [...this.items, ...more.filter((item) => !known.includes(this.key(item)))];
  }
}
