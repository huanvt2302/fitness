import { formatNumber, t } from '../../lib/i18n';

/** Whole kilograms. The unit is in the title. */
export const lifted = (grams: number | null): string =>
  grams === null ? t('activity.missing') : formatNumber(grams / 1000);
