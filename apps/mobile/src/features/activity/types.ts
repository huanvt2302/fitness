import { t } from '../../lib/i18n';
import type { ActivityType } from '../../lib/ipc';

const TYPES: ActivityType[] = ['GYM', 'RUNNING', 'WALKING', 'CYCLING', 'SWIMMING', 'OTHER'];

export const typeOptions = () => TYPES.map((value) => ({ value, label: t(`activity.${value}`) }));
