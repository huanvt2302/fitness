import { plural, t } from '../../lib/i18n';
import type { Companion, CompanionForm } from '../../lib/ipc';

const files = import.meta.glob<string>('../../assets/companions/*.webp', {
  eager: true,
  query: '?url',
  import: 'default',
});

export const picture = ({ species, stage }: CompanionForm): string | undefined =>
  files[`../../assets/companions/${species.toLowerCase()}-${stage}.webp`];

/** Behind the animal. It changes with the weeks in a row. */
export const backdrop = (color: number): string => `background: var(--streak-${color})`;

export const streakText = ({ streak }: Companion): string =>
  streak ? plural('companion.streak', streak) : t('companion.streak.none');

export const formName = ({ species, stage }: CompanionForm): string =>
  t(`companion.${species}.${stage as 1 | 2 | 3}`);

export const weekText = ({ days, daysNeeded }: Companion): string =>
  days >= daysNeeded ? t('companion.week.done') : t('companion.week', { days, needed: daysNeeded });
