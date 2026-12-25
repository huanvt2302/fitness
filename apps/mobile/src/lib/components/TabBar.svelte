<script lang="ts">
  import { t } from '../i18n';
  import { router, type TabName } from '../router.svelte';
  import Icon from './Icon.svelte';

  const tabs: TabName[] = ['feed', 'friends', 'activity', 'profile'];
</script>

<!-- Columns are measured in letters: with very large text on a small screen the tabs use two rows. -->
<nav
  aria-label={t('tab.label')}
  class="border-t border-line bg-surface"
  style:padding-bottom="env(safe-area-inset-bottom)"
>
  <ul class="mx-auto grid max-w-lg grid-cols-[repeat(auto-fit,minmax(9ch,1fr))] text-xs">
    {#each tabs as name (name)}
      {const active = $derived(router.screen.route.name === name)}
      <li>
        <button
          type="button"
          aria-current={active ? 'page' : undefined}
          class="flex min-h-14 w-full flex-col items-center justify-center gap-0.5 px-1 py-1.5 {active
            ? 'font-bold text-accent-ink'
            : 'font-medium text-muted'}"
          onclick={() => void router.tab(name)}
        >
          <span class="rounded-full px-4 py-0.5 {active ? 'bg-accent-soft' : ''}"><Icon {name} /></span>
          {t(`tab.${name}`)}
        </button>
      </li>
    {/each}
  </ul>
</nav>
