import { formatNumber, isMessageKey, t } from '../../lib/i18n';

/** An exercise as the AI names it: a key of a built-in one, or `custom-1`. Names of own exercises are not sent. */
export function builtInName(key: string): string {
  const own = /^custom-(\d+)$/.exec(key)?.[1];
  if (own) return t('coach.sent.custom', { number: own });
  const name = `exercise.${key}`;
  return isMessageKey(name) ? t(name) : key;
}

/** `3 × 8, rest 90 s`. A person can remove targets from a routine of the plan. */
export function targetText(sets: number | null, reps: number | null, rest: number | null): string {
  const parts = [
    ...(sets !== null && reps !== null ? [`${formatNumber(sets)} × ${formatNumber(reps)}`] : []),
    ...(rest !== null ? [t('coach.rest', { seconds: rest })] : []),
  ];
  return parts.join(', ') || t('coach.noTarget');
}
