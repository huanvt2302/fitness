import { Channel, invoke } from '@tauri-apps/api/core';

import type { ActiveRun, AppEvent, Commands, IpcError } from './bindings';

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

/** The details of a failed command. Programming errors are not hidden. */
export function commandError(error: unknown): IpcError {
  if (error instanceof CommandError) return error.detail;
  throw error;
}

async function send<T>(name: string, args: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(name, args);
  } catch (error) {
    throw new CommandError(isIpcError(error) ? error : INTERNAL);
  }
}

export function call<K extends Name>(name: K, ...args: Args<K>): Promise<Commands[K]['response']> {
  return send(name, args.length ? { request: args[0] } : {});
}

/** Calls `update` with the current run, then after every change. Rust replaces an earlier watcher. */
export async function watchRun(update: (run: ActiveRun | null) => void): Promise<void> {
  const channel = new Channel<ActiveRun | null>(update);
  await send('run_watch', { channel });
}

/** Calls `update` when something changed without the interface. Rust replaces an earlier watcher. */
export async function watchApp(update: (event: AppEvent) => void): Promise<void> {
  const channel = new Channel<AppEvent>(update);
  await send('app_watch', { channel });
}
