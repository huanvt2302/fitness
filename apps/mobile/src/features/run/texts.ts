import { formatFixed, t } from '../../lib/i18n';
import type { ActiveRun } from '../../lib/ipc';

export function stateText({ state }: ActiveRun): string {
  if (state === 'INTERRUPTED') return t('run.bar.interrupted');
  return t(state === 'PAUSED' ? 'run.paused' : 'run.recording');
}

/** Always two decimals, so that the number does not jump while it runs. */
export const shortKilometres = (m: number | null): string | null =>
  m === null ? null : `${formatFixed(m / 1000, 2)} km`;
