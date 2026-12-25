import { CommandError, type IpcError } from './ipc';

/** Runs an action and gives a failed command to the screen. Programming errors are not hidden. */
export type Attempt = (action: () => Promise<void>) => Promise<void>;

export function createAttempt(show: (error: IpcError | undefined) => void): Attempt {
  return async (action) => {
    show(undefined);
    try {
      await action();
    } catch (error) {
      if (!(error instanceof CommandError)) throw error;
      show(error.detail);
    }
  };
}
