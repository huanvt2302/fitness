import type { IconName } from '../../lib/components/Icon.svelte';
import { t } from '../../lib/i18n';
import type { ActivityType } from '../../lib/ipc';

const ICONS: Record<ActivityType, IconName> = {
  GYM: 'STRONG',
  RUNNING: 'activity',
  WALKING: 'path',
  CYCLING: 'bike',
  SWIMMING: 'waves',
  OTHER: 'star',
};
export const activityIcon = (type: ActivityType) => ICONS[type];

const TYPES: ActivityType[] = ['GYM', 'RUNNING', 'WALKING', 'CYCLING', 'SWIMMING', 'OTHER'];

export const typeOptions = () => TYPES.map((value) => ({ value, label: t(`activity.${value}`) }));
