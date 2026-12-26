<script lang="ts">
  import { t } from '../i18n';
  import { router, type TabName } from '../router.svelte';
  import Icon from './Icon.svelte';

  const tabs: TabName[] = ['feed', 'friends', 'activity', 'profile'];
</script>

<!-- It floats, but keeps its place in the page, so the end of a screen can be scrolled clear of it. -->
<!-- Columns are measured in letters: with very large text on a small screen the tabs use two rows. -->
<nav
  aria-label={t('tab.label')}
  class="mx-auto w-[calc(100%-2rem)] max-w-md rounded-[2rem] bg-surface p-1.5 shadow-float"
>
  <ul class="grid grid-cols-[repeat(auto-fit,minmax(9ch,1fr))] text-xs">
    {#each tabs as name (name)}
      {const active = $derived(router.screen.route.name === name)}
      <li>
        <button
          type="button"
          aria-current={active ? 'page' : undefined}
          class="flex min-h-14 w-full press flex-col items-center justify-center gap-1 px-1 py-1 {active
            ? 'font-semibold text-ink'
            : 'font-medium text-muted'}"
          onclick={() => void router.tab(name)}
        >
          <span
            class="rounded-full px-4 py-1 transition-colors duration-200 {active
              ? 'bg-primary text-on-primary'
              : ''}"
          >
            <Icon {name} size={22} />
          </span>
          {t(`tab.${name}`)}
        </button>
      </li>
    {/each}
  </ul>
</nav>
