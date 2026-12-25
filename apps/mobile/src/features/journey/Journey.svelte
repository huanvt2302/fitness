<script lang="ts">
  import { onMount, untrack } from 'svelte';

  import Empty from '../../lib/components/Empty.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import Image from '../../lib/components/Image.svelte';
  import PagerEnd from '../../lib/components/PagerEnd.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { fitness } from '../../lib/fitness.svelte';
  import { formatDay, formatNumber, formatTime, plural, t } from '../../lib/i18n';
  import { call, commandError, type JourneyMonth, type Milestone } from '../../lib/ipc';
  import { Pager } from '../../lib/pager.svelte';
  import { postPicture } from '../../lib/pictures';
  import { router } from '../../lib/router.svelte';
  import { session } from '../../lib/session.svelte';
  import { kilometres } from '../../lib/values';

  /** When the list of photos was read. The rest is on this phone. */
  let readAtMs = $state<number | null>(null);
  /** The list could not be read now, so newer photos can be missing. */
  let isOld = $state(false);

  const pager = new Pager<JourneyMonth>(
    async (before) => {
      const { months, nextBefore, photosReadAtMs } = await call('journey_get', { before });
      readAtMs = photosReadAtMs;
      return { items: months, nextCursor: nextBefore };
    },
    ({ month }) => month,
  );

  async function readPhotos() {
    try {
      await call('journey_read_photos');
      isOld = false;
      await pager.reload();
    } catch (error) {
      if (!(await session.endedBy(commandError(error)))) isOld = true;
    }
  }

  onMount(() => void readPhotos());
  $effect(() => {
    void fitness.version;
    untrack(() => void pager.reload());
  });

  const day = (date: string) => formatDay(date, { dateStyle: 'medium' });
  const total = ({ workouts, activeMs, distanceM }: JourneyMonth) =>
    [
      plural('count.workouts', workouts),
      t('journey.time', { count: formatNumber(Math.floor(activeMs / 60_000)) }),
      ...(distanceM ? [kilometres(distanceM)] : []),
    ].join(' · ');
  const sentence = ({ kind, value }: Milestone) =>
    t(`milestone.${kind}`, { count: formatNumber(value), km: formatNumber(value / 1000, 2) });
</script>

<Screen title={t('journey.title')}>
  <p class="flex gap-2 text-muted"><Icon name="lock" size={20} />{t('journey.private')}</p>
  {#if isOld}
    <p role="status" class="rounded-2xl border border-control p-4">
      {readAtMs === null
        ? t('journey.photosMissing')
        : t('journey.photosAsOf', { time: formatTime(readAtMs) })}
    </p>
  {/if}
  {#if pager.loaded && !pager.items.length && !pager.cursor}<Empty text={t('journey.empty')} />{/if}
  {#each pager.items as month (month.month)}
    <Section title={formatDay(`${month.month}-01`, { month: 'long', year: 'numeric' })}>
      {#if month.workouts}<p>{total(month)}</p>{/if}
      {#if month.withoutDistance}
        <p class="text-sm text-muted">{t('progress.noDistance', { count: month.withoutDistance })}</p>
      {/if}
      {#if month.milestones.length}
        <ul class="overflow-hidden rounded-2xl border border-line bg-surface">
          {#each month.milestones as item (item.kind + item.value)}
            <li class="border-b border-line last:border-b-0">
              <button
                type="button"
                class="flex min-h-14 w-full items-center gap-3 px-4 py-3 text-left active:bg-accent-soft"
                onclick={() => void router.push({ name: 'activity-view', id: item.sessionId })}
              >
                <span class="text-accent-ink"><Icon name="star" /></span>
                <span class="min-w-0 flex-1">
                  <span class="block font-medium">{sentence(item)}</span>
                  <span class="block text-sm text-muted">{day(item.date)}</span>
                </span>
                <span class="text-muted"><Icon name="next" size={18} /></span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
      {#if month.photos.length}
        <ul class="grid grid-cols-3 gap-2">
          {#each month.photos as photo (photo.mediaId)}
            {const name = $derived(t('journey.photo', { day: day(photo.date) }))}
            <li>
              <button
                type="button"
                aria-label={name}
                class="flex aspect-square w-full items-center justify-center overflow-hidden rounded-xl bg-accent-soft text-accent-ink"
                onclick={() => void router.push({ name: 'post', id: photo.postId })}
              >
                <Image
                  src={postPicture(photo.postId, photo.mediaId)}
                  width={photo.width}
                  height={photo.height}
                  alt=""
                  class="size-full object-cover"
                >
                  {#snippet fallback()}<Icon name="photo" size={32} />{/snippet}
                </Image>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </Section>
  {/each}
  <PagerEnd {pager} />
</Screen>
