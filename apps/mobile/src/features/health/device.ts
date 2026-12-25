import { t } from '../../lib/i18n';
import type { DeviceKind } from '../../lib/ipc';

/** For example "Test Watch (Watch)". Empty when the other app did not tell. */
export function deviceText({ device, deviceKind }: { device: string | null; deviceKind: DeviceKind | null }) {
  const kind = deviceKind && t(`origin.${deviceKind}`);
  return device && kind ? `${device} (${kind})` : (device ?? kind ?? '');
}
