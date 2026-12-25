<script lang="ts">
  import Avatar from '../../lib/components/Avatar.svelte';
  import { formatDay, t } from '../../lib/i18n';
  import type { Challenge, UserCard } from '../../lib/ipc';
  import { localDay, offsetAt } from '../../lib/dates';
  import { valueText } from './texts';

  /** A preview uses the same row, so a person sees exactly what the group will see. */
  type Props = { challenge: Challenge; user: UserCard; value: number; sharedAtMs: number };
  let { challenge, user, value, sharedAtMs }: Props = $props();
  const share = $derived(Math.min(value / challenge.target, 1) * 100);
  const day = $derived(
    formatDay(localDay(sharedAtMs, offsetAt(sharedAtMs)), { day: 'numeric', month: 'long' }),
  );
</script>

<div class="flex items-center gap-3 p-3">
  <Avatar {user} />
  <div class="flex min-w-0 flex-1 flex-col gap-1">
    <p class="font-bold">{user.displayName}</p>
    <p>{valueText(challenge.kind, value)}</p>
    <div class="h-2 overflow-hidden rounded-full bg-accent-soft" aria-hidden="true">
      <div class="h-full rounded-full bg-accent" style:width="{share}%"></div>
    </div>
    <p class="text-sm text-muted">{t('challenge.shared', { day })}</p>
  </div>
</div>
