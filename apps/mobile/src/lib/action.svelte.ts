import { commandError, type IpcError } from './ipc';
import { session } from './session.svelte';

/** Runs one piece of work at a time, so repeated taps have one effect, and keeps its error for the screen. */
export class Action {
  busy = $state(false);
  error = $state.raw<IpcError>();
  #next: (() => Promise<void>) | undefined;

  /** Answers whether the work was done. */
  run = async (work: () => Promise<void>): Promise<boolean> => {
    if (this.busy) return false;
    this.busy = true;
    this.error = undefined;
    try {
      await work();
      return true;
    } catch (error) {
      const detail = commandError(error);
      if (!(await session.endedBy(detail))) this.error = detail;
      return false;
    } finally {
      this.busy = false;
    }
  };

  /**
   * For choices that are saved at once: while one is being saved, the last one asked for waits and follows.
   * Answers whether everything has ended, so that only then the screen shows what was saved.
   */
  runLast = async (work: () => Promise<void>): Promise<boolean> => {
    this.#next = work;
    if (this.busy) return false;
    while (this.#next) {
      const next = this.#next;
      this.#next = undefined;
      await this.run(next);
    }
    return true;
  };
}
