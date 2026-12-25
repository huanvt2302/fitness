import { fitness } from './fitness.svelte';
import { call, commandError, type HealthDataType, type HealthStatus, type SyncResult } from './ipc';
import { session } from './session.svelte';

/** Runs one import from Health Connect at a time. */
class Health {
  importing = $state(false);
  #running: Promise<unknown> | undefined;
  #asking = false;

  /** When the app is opened. Rust decides whether it is time. What went wrong is shown on the screen only. */
  automatic = async () => {
    // Closing Android's question looks like opening the app. The answer to it starts the import.
    if (this.#asking || this.#running || session.status?.session !== 'SIGNED_IN') return;
    try {
      await this.#import(true);
    } catch (error) {
      if (!(await session.endedBy(commandError(error)))) fitness.changed();
    }
  };

  /** When the person asks. It waits for an import that already runs. */
  import = async (): Promise<SyncResult | null> => {
    while (this.#running) await this.#running.catch(() => {});
    return this.#import(false);
  };

  allow = async (types: HealthDataType[]): Promise<HealthStatus> => {
    this.#asking = true;
    try {
      return await call('health_request_permissions', { types });
    } finally {
      this.#asking = false;
    }
  };

  async #import(automatic: boolean): Promise<SyncResult | null> {
    const running = call('health_sync', { automatic });
    this.#running = running;
    this.importing = !automatic;
    try {
      const result = await running;
      if (result) fitness.changed();
      return result;
    } finally {
      this.#running = undefined;
      this.importing = false;
    }
  }
}

export const health = new Health();
