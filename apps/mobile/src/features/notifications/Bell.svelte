<script lang="ts">
  import { onMount } from 'svelte';

  import IconButton from '../../lib/components/IconButton.svelte';
  import { t } from '../../lib/i18n';
  import { notifications } from '../../lib/notifications.svelte';
  import { router } from '../../lib/router.svelte';

  const count = $derived(notifications.unread > 98 ? '99+' : String(notifications.unread));

  onMount(() => void notifications.check());
</script>

<svelte:document onvisibilitychange={() => !document.hidden && void notifications.check()} />

<span class="relative">
  <IconButton
    icon="bell"
    label={notifications.unread ? t('notifications.unread', { count }) : t('notifications.title')}
    onclick={() => void router.push({ name: 'notifications' })}
  />
  {#if notifications.unread}
    <span
      aria-hidden="true"
      class="pointer-events-none absolute top-0 right-0 min-w-5 rounded-full bg-primary px-1 text-center text-xs font-bold text-on-primary"
    >
      {count}
    </span>
  {/if}
</span>
