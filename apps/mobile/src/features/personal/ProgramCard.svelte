<script lang="ts">
  import Icon from '../../lib/components/Icon.svelte';
  import { t, weekdayName } from '../../lib/i18n';
  import type { Program } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';

  let { program }: { program: Program } = $props();
</script>

<button
  type="button"
  class="flex w-full press items-center gap-3 card p-5 text-left {program.isSuggested
    ? 'ring-2 ring-accent'
    : ''}"
  onclick={() => void router.push({ name: 'program', key: program.key })}
>
  <span class="flex min-w-0 flex-1 flex-col gap-1">
    {#if program.isSuggested}
      <span class="self-start rounded-full bg-accent px-3 py-0.5 text-sm font-semibold text-on-accent">
        {t('program.suggested')}
      </span>
    {/if}
    <span class="text-lg font-semibold tracking-tight">{t(`program.${program.key}`)}</span>
    <span class="text-muted">{t(`program.${program.key}.about`)}</span>
    <span class="text-sm">
      {t('program.suits', { classes: program.classes.map((c) => t(`program.class.${c}`)).join(', ') })}
    </span>
    <span class="text-sm text-muted">{program.days.map((day) => weekdayName(day.weekday)).join(', ')}</span>
  </span>
  <Icon name="next" size={18} />
</button>
