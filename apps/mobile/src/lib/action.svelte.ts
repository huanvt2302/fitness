import { commandError, type IpcError } from './ipc';
import { notice } from './notice.svelte';
import { session } from './session.svelte';

type Work = () => Promise<void>;

/** Runs one piece of work at a time, so repeated taps have one effect, and keeps its error for the screen. */
export class Action {
  busy = $state(false);
  error = $state.raw<IpcError>();
  #next: Work | undefined;

  /** For what the person asked for. The message about the action before goes away. Answers whether it was done. */
  run = (work: Work): Promise<boolean> => {
    if (!this.busy) notice.clear();
    return this.read(work);
  };

  /** For what a screen reads by itself, which leaves the message about the last action. */
  read = async (work: Work): Promise<boolean> => {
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
  runLast = (work: Work): Promise<boolean> => {
    notice.clear();
    return this.readLast(work);
  };

  /** The same for reading: what is asked for during a reading is read after it. */
  readLast = async (work: Work): Promise<boolean> => {
    this.#next = work;
    if (this.busy) return false;
    while (this.#next) {
      const next = this.#next;
      this.#next = undefined;
      await this.read(next);
    }
    return true;
  };
}
