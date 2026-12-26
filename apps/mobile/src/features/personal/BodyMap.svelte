<script lang="ts" module>
  import type { MuscleGroup } from '../../lib/ipc';

  type Part = { muscle?: MuscleGroup; path: string };

  /** The right half of a person on a grid of 100 by 230, drawn for this app. The left half is its mirror image. */
  const HEAD = 'M50 6c8 0 13 6 13 14s-5 15-13 15z';
  const NECK = 'M50 34h7l1 8h-8z';
  const HAND = 'M85 117q7 0 7 7t-6 8q-5-1-5-8z';
  const FOOT = 'M54 212h11l5 9q-1 3-5 3H54z';
  const SHOULDER = 'M66 43q14 0 17 16-9 3-16-3-3-6-1-13z';
  const ARM = 'M73 62q6 2 11 0 5 14 4 26l3 25q-4 3-8 1l-6-26q-5-14-4-26z';
  const FRONT: Part[] = [
    { path: HEAD },
    { path: NECK },
    { path: HAND },
    { path: FOOT },
    { muscle: 'SHOULDERS', path: SHOULDER },
    { muscle: 'ARMS', path: ARM },
    { muscle: 'CHEST', path: 'M51 44h13q0 9 6 15-1 15-12 15-5 0-7-3z' },
    { muscle: 'CORE', path: 'M51 76q10 2 17-4l-1 22 3 16q-9 9-19 10z' },
    { muscle: 'LEGS', path: 'M51 123q11-1 20-9 4 24-2 46 3 24-4 49H55q-3-24-1-46-3-20-3-40z' },
  ];
  const BACK: Part[] = [
    { path: HEAD },
    { path: NECK },
    { path: HAND },
    { path: FOOT },
    { muscle: 'SHOULDERS', path: SHOULDER },
    { muscle: 'ARMS', path: ARM },
    { muscle: 'BACK', path: 'M51 44h13q0 9 7 16 0 17-5 28l2 16q-8 6-17 6z' },
    { muscle: 'LEGS', path: 'M51 113q10 0 18-6 7 26 0 53 3 24-4 49H55q-3-24-1-46-3-20-3-50z' },
  ];
</script>

<script lang="ts">
  import { t } from '../../lib/i18n';
  import { MUSCLES } from '../gym/muscles';

  let { value = $bindable() }: { value: MuscleGroup[] } = $props();
  const id = $props.id();

  const toggle = (muscle: MuscleGroup) =>
    void (value = value.includes(muscle) ? value.filter((one) => one !== muscle) : [...value, muscle]);

  /** A short way for fingers. The same choices are below as ordinary inputs, also for TalkBack. */
  function touch(drawing: Element) {
    const tapped = (event: Event) => {
      const muscle = (event.target as Element).getAttribute('data-muscle');
      if (muscle) toggle(muscle as MuscleGroup);
    };
    drawing.addEventListener('click', tapped);
    return () => drawing.removeEventListener('click', tapped);
  }
</script>

{#snippet figure(parts: Part[], name: string)}
  <div class="flex min-w-0 flex-1 flex-col items-center gap-2">
    <svg viewBox="0 0 100 230" class="h-72 max-w-full" stroke-linejoin="round" stroke-width="1.5">
      {#each ['', 'matrix(-1 0 0 1 100 0)'] as mirror (mirror)}
        <g transform={mirror || undefined}>
          {#each parts as { muscle, path } (path)}
            <path
              d={path}
              data-muscle={muscle}
              class="transition-colors duration-200 {muscle
                ? value.includes(muscle)
                  ? 'cursor-pointer fill-accent stroke-surface'
                  : 'cursor-pointer fill-bar/45 stroke-surface'
                : 'fill-soft'}"
            />
          {/each}
        </g>
      {/each}
    </svg>
    <span class="text-sm text-muted">{name}</span>
  </div>
{/snippet}

<div class="flex card p-5" aria-hidden="true" {@attach touch}>
  {@render figure(FRONT, t('personal.body.front'))}
  {@render figure(BACK, t('personal.body.back'))}
</div>
<fieldset class="min-w-0">
  <legend class="mb-3 font-medium">{t('personal.MUSCLES.label')}</legend>
  <div class="flex flex-wrap gap-2">
    {#each MUSCLES.filter((muscle) => muscle !== 'FULL_BODY') as muscle (muscle)}
      <label
        class="relative flex min-h-12 press items-center rounded-full px-5 font-semibold has-focus-visible:outline-3 has-focus-visible:outline-offset-2 has-focus-visible:outline-accent {value.includes(
          muscle,
        )
          ? 'bg-accent text-on-accent'
          : 'bg-surface shadow-card'}"
      >
        <input
          type="checkbox"
          name={id}
          class="absolute inset-0 size-full opacity-0"
          checked={value.includes(muscle)}
          onchange={() => toggle(muscle)}
        />
        {t(`muscle.${muscle}`)}
      </label>
    {/each}
  </div>
</fieldset>
