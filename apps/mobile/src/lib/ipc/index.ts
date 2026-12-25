import { Channel, invoke } from '@tauri-apps/api/core';

import type { ActiveRun, Commands, IpcError } from './bindings';

export type * from './bindings';

type Name = keyof Commands;
type Args<K extends Name> = Commands[K]['request'] extends null ? [] : [request: Commands[K]['request']];

/** Every failure becomes this class, so screens handle one error type. */
export class CommandError extends Error {
  constructor(readonly detail: IpcError) {
    super(detail.code);
    this.name = 'CommandError';
  }
}

const INTERNAL: IpcError = { code: 'INTERNAL', messageKey: 'error.internal', retryable: true, fields: [] };

function isIpcError(value: unknown): value is IpcError {
  return typeof value === 'object' && value !== null && 'code' in value && 'messageKey' in value;
}

export async function call<K extends Name>(name: K, ...args: Args<K>): Promise<Commands[K]['response']> {
  try {
    return await invoke<Commands[K]['response']>(name, args.length ? { request: args[0] } : {});
  } catch (error) {
    throw new CommandError(isIpcError(error) ? error : INTERNAL);
  }
}

/** Calls `update` with the current run, then after every change. Rust replaces an earlier watcher. */
export async function watchRun(update: (run: ActiveRun | null) => void): Promise<void> {
  const channel = new Channel<ActiveRun | null>(update);
  await invoke('run_watch', { channel });
}
