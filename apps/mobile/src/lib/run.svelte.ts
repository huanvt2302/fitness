import { watchRun, type ActiveRun } from './ipc';

const ENDED = ['COMPLETED', 'DISCARDED'];

/** The GPS run. Rust has one watcher, so the screens share what it tells. */
class Run {
  current = $state.raw<ActiveRun | null>(null);
  open = $derived(this.current && !ENDED.includes(this.current.state) ? this.current : null);
  watch = () => watchRun((run) => (this.current = run));
}

export const run = new Run();
