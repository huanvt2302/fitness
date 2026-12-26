<script lang="ts">
  import Icon from '../../lib/components/Icon.svelte';
  import { t } from '../../lib/i18n';
  import type { Companion } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { backdrop, formName, picture, streakText, weekText } from './forms';

  let { companion }: { companion: Companion } = $props();
  const form = $derived(companion.form);
</script>

<button
  type="button"
  class="flex w-full press flex-wrap items-center gap-4 card p-4 text-left"
  onclick={() => void router.push({ name: 'companion' })}
>
  <img
    src={picture(form)}
    alt=""
    class="size-20 rounded-2xl object-contain"
    style={backdrop(companion.color)}
  />
  <span class="flex min-w-0 flex-1 basis-32 flex-col gap-1">
    {#if companion.isNew}
      <span class="self-start rounded-full bg-accent px-3 py-0.5 text-sm font-semibold text-on-accent">
        {t('companion.new')}
      </span>
    {/if}
    <span class="text-lg font-semibold tracking-tight">
      {formName(form)} · {t('companion.level', { level: companion.level })}
    </span>
    {#if companion.streak}<span class="font-medium">{streakText(companion)}</span>{/if}
    <span class="text-sm text-muted">{weekText(companion)}</span>
  </span>
  <Icon name="next" size={18} />
</button>
