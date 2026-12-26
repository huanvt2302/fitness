import { formatNumber, isMessageKey, plural, t } from './i18n';
import { CommandError, type ActivityRecord, type Exercise, type GymSet } from './ipc';

/** An input that cannot be sent, reported like the errors that Rust finds. */
export const wrong = (field: string, reason: string) =>
  new CommandError({
    code: 'VALIDATION',
    messageKey: 'error.validation',
    retryable: false,
    fields: [{ field, reason }],
  });

/** Accepts a comma or a point. An empty text is `null`. */
export function readNumber(text: string, field: string, digits = 0): number | null {
  const plain = text.trim().replace(',', '.');
  if (!plain) return null;
  const pattern = digits ? new RegExp(`^\\d{1,7}(\\.\\d{1,${digits}})?$`) : /^\d{1,7}$/;
  if (!pattern.test(plain)) throw wrong(field, 'notANumber');
  return Number(plain);
}

/** Kilograms or kilometres as whole grams or metres. */
export function readThousands(text: string, field: string): number | null {
  const value = readNumber(text, field, 3);
  return value === null ? null : Math.round(value * 1000);
}

/** For an input: without separators for thousands, because it is read again. */
export const writeThousands = (value: number | null): string =>
  value === null ? '' : String(Math.round(value) / 1000);

/** `1:05:09` or `5:09`. */
export function clock(ms: number): string {
  const seconds = Math.max(0, Math.floor(ms / 1000));
  const parts = [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, seconds % 60];
  const shown = parts[0] ? parts : parts.slice(1);
  return shown.map((part, i) => (i ? String(part).padStart(2, '0') : part)).join(':');
}

export const kilometres = (m: number | null): string =>
  m === null ? t('activity.missing') : `${formatNumber(m / 1000, 2)} km`;
export const kilograms = (g: number): string => `${formatNumber(g / 1000, 3)} kg`;
export const pace = (secondsPerKm: number): string => `${clock(secondsPerKm * 1000)} /km`;

export const recordText = ({ kind, value }: Pick<ActivityRecord, 'kind' | 'value'>): string =>
  kind === 'LONGEST_RUN'
    ? kilometres(value)
    : kind === 'FASTEST_RUN'
      ? pace(Math.round(value))
      : clock(value);

/** Built-in exercises have a key as their name. */
export function exerciseName({ name, isCustom }: Exercise): string {
  const key = `exercise.${name}`;
  return !isCustom && isMessageKey(key) ? t(key) : name;
}

/** `8 × 60 kg`, only the repetitions without a weight, or that it was done without either. */
export const setText = ({ reps, weightG }: Pick<GymSet, 'reps' | 'weightG'>): string =>
  reps === null
    ? t('guided.set.plain')
    : weightG === null
      ? plural('gym.set.reps', reps)
      : t('gym.set.value', { reps, weight: kilograms(weightG) });

/** `1 h 15 min`, in whole minutes. */
export function duration(ms: number): string {
  const minutes = Math.round(ms / 60_000);
  const [hours, rest] = [Math.floor(minutes / 60), minutes % 60];
  return hours ? t('quick.hours', { hours, minutes: rest }) : t('plan.minutes', { count: rest });
}

/** Never "0 MB" for something. */
export const megabytes = (bytes: number): string => `${formatNumber(Math.max(bytes / 1e6, 0.1), 1)} MB`;
