<script lang="ts" module>
  import { readNumber } from '../../lib/values';

  /** Hours and minutes as typed. */
  export type LengthText = { hours: string; minutes: string };

  export function lengthText(ms: number): LengthText {
    const minutes = Math.round(ms / 60_000);
    return { hours: String(Math.floor(minutes / 60)), minutes: String(minutes % 60) };
  }

  export function readLength({ hours, minutes }: LengthText): number {
    const [h, min] = [readNumber(hours, 'activeMs'), readNumber(minutes, 'activeMs')];
    return ((h ?? 0) * 60 + (min ?? 0)) * 60_000;
  }
</script>

<script lang="ts">
  import Field from '../../lib/components/Field.svelte';
  import { t } from '../../lib/i18n';

  let { value = $bindable(), error }: { value: LengthText; error?: string | undefined } = $props();
</script>

<fieldset class="min-w-0">
  <legend class="mb-1.5 font-semibold">{t('activity.length')}</legend>
  <div class="grid grid-cols-[repeat(auto-fit,minmax(8rem,1fr))] gap-3">
    <Field label={t('activity.hours')} bind:value={value.hours} inputmode="numeric" {error} />
    <Field label={t('activity.minutes')} bind:value={value.minutes} inputmode="numeric" />
  </div>
</fieldset>
