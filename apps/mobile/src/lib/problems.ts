import { call } from './ipc';

/** A screen that fails again and again must not push out everything else. */
const MOST = 5;
let left = MOST;

/** The script, line and column. The message is left out, because it can hold what a person typed. */
export function placeOf(error: unknown): string {
  if (!(error instanceof Error) || !error.stack) return 'unknown';
  const lines = error.stack.slice(error.stack.indexOf(error.message) + error.message.length);
  return (
    lines.match(/[\w.-]+\.(?:js|ts|svelte)(?=[?:])[^\s:)]*:\d+:\d+/)?.[0].replace(/\?[^:]*/, '') ?? 'unknown'
  );
}

/** Writes the place into the list of problems on this phone. */
export function reportProblem(error: unknown) {
  if (left === 0) return;
  left--;
  // Without a core there is nowhere to write it, and a report about a report would never end.
  call('problem_report', { place: placeOf(error) }).catch(() => {});
}

export function watchProblems() {
  addEventListener('error', (event) => reportProblem(event.error));
  addEventListener('unhandledrejection', (event) => reportProblem(event.reason));
}
