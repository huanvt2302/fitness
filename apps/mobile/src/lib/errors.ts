import { isMessageKey, t, translateKey } from './i18n';
import type { ErrorCode, FieldError, IpcError } from './ipc';

const specific = ({ field, reason }: FieldError) => `field.${field}.${reason}`;

/** The text to show beside one field. */
export function fieldText(error: IpcError | undefined, field: string): string | undefined {
  const match = error?.fields.find((item) => item.field === field);
  if (!match) return undefined;
  return t([specific(match), `field.${match.reason}`].find(isMessageKey) ?? 'field.invalid');
}

const REFUSED: ErrorCode[] = [
  'VALIDATION',
  'UNAUTHENTICATED',
  'NOT_FOUND',
  'CONFLICT',
  'RATE_LIMITED',
  'PERMISSION_DENIED',
];

/** Whether a change may have been made although it failed, because only its answer was lost. */
export const isUnclear = (error: IpcError) => !REFUSED.includes(error.code);

export function hasField(error: IpcError, field: string, reason: string): boolean {
  return error.fields.some((item) => item.field === field && item.reason === reason);
}

/** The change was based on older words or an older audience. Only the person can decide to make it again. */
export const isOutdated = (error: IpcError) => error.fields.some(({ reason }) => reason === 'outdated');

/** The text for the whole error. `shown` names the fields that show their own text. */
export function describe(error: IpcError, shown: readonly string[] = []): string {
  const others = error.fields.filter((item) => !shown.includes(item.field));
  if (error.fields.length > 0 && others.length === 0) return t('error.validation');
  return translateKey(others.map(specific).find(isMessageKey) ?? error.messageKey);
}
