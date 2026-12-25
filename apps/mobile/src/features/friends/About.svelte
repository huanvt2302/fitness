<script lang="ts">
  import { t } from '../../lib/i18n';
  import type { ActivityType } from '../../lib/ipc';

  let { bio, activities }: { bio: string | null; activities: ActivityType[] } = $props();
</script>

{#if bio || activities.length}
  <dl class="flex flex-col gap-3 rounded-2xl border border-line bg-surface p-4">
    {#if bio}
      <div>
        <dt class="text-sm text-muted">{t('person.bio')}</dt>
        <dd class="whitespace-pre-line">{bio}</dd>
      </div>
    {/if}
    {#if activities.length}
      <div>
        <dt class="text-sm text-muted">{t('person.activities')}</dt>
        <dd>{activities.map((type) => t(`activity.${type}`)).join(', ')}</dd>
      </div>
    {/if}
  </dl>
{/if}
