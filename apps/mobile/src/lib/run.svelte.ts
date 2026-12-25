import { Action } from './action.svelte';
import { fitness } from './fitness.svelte';
import { watchRun, type ActiveRun } from './ipc';

const ENDED = ['COMPLETED', 'DISCARDED'];
/** Rust tells more often than this. After it, nobody knows whether the run is still recorded. */
const RUNS_ON_MS = 15_000;

/** The GPS run. The shell watches it, and every screen reads it here. */
class Run {
  #told = $state.raw<ActiveRun | null>(null);
  #toldAt = 0;
  #now = $state(0);
  readonly watching = new Action();

  open = $derived(this.#told && !ENDED.includes(this.#told.state) ? this.#told : null);
  /** The last thing that Rust told, also about a run that has ended. */
  last = $derived(this.#told);
  /** Goes on between two answers of Rust. */
  activeMs = $derived.by(() => {
    if (!this.open) return 0;
    const since = this.open.state === 'RECORDING' ? Math.min(RUNS_ON_MS, this.#now - this.#toldAt) : 0;
    return this.open.activeMs + Math.max(0, since);
  });

  tell = (run: ActiveRun | null) => {
    const wasOpen = this.open !== null;
    this.#toldAt = this.#now = performance.now();
    this.#told = run;
    if (wasOpen && !this.open) fitness.changed();
  };

  /** Lasts until the page is replaced. A later call takes over, also for another account. */
  watch = () => void this.watching.readLast(() => watchRun(this.tell));

  /** Lets the shown time go on. Call it in an effect. */
  tick = () => {
    const timer = setInterval(() => (this.#now = performance.now()), 500);
    return () => clearInterval(timer);
  };
}

export const run = new Run();
