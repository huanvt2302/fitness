import { untrack } from 'svelte';

import { commandError, type IpcError } from './ipc';
import { session } from './session.svelte';

/** Tells every open screen to read its records again. */
class Fitness {
  version = $state(0);
  changed = () => void untrack(() => this.version++);
}

export const fitness = new Fitness();

/**
 * What a screen reads from the phone. It is read again after every change, and when a value that `read` uses
 * changes. Create it while a component is created.
 */
export class Source<T> {
  value = $state.raw<T>();
  busy = $state(false);
  error = $state.raw<IpcError>();
  /** Only the answer to the newest question is used. */
  #turn = 0;

  constructor(private readonly read: () => Promise<T>) {
    $effect(() => {
      void fitness.version;
      void this.reload();
    });
  }

  reload = async () => {
    const turn = ++this.#turn;
    const answer = this.read();
    this.busy = true;
    this.error = undefined;
    try {
      const value = await answer;
      if (turn === this.#turn) this.value = value;
    } catch (error) {
      const detail = commandError(error);
      if (turn === this.#turn && !(await session.endedBy(detail))) this.error = detail;
    } finally {
      if (turn === this.#turn) this.busy = false;
    }
  };
}
