<script lang="ts">
  import { onMount, untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Icon, { type IconName } from '../../lib/components/Icon.svelte';
  import IconButton from '../../lib/components/IconButton.svelte';
  import { fitness } from '../../lib/fitness.svelte';
  import { plural, t } from '../../lib/i18n';
  import { call, type GymWorkout } from '../../lib/ipc';
  import { router } from '../../lib/router.svelte';
  import { settings } from '../../lib/settings.svelte';
  import { limitedText } from '../../lib/text';
  import { exerciseName } from '../../lib/values';
  import Clock from '../activity/Clock.svelte';
  import { LONG_MS, timed, withGym, type Timed } from '../activity/open';
  import ExerciseStage from './ExerciseStage.svelte';
  import { lastSet, nextOpen, setLabel, share } from './guided';
  import Rest from './Rest.svelte';

  type Props = {
    open: Timed;
    gym: GymWorkout;
    action: Action;
    changed: (open: Timed) => void;
    /** Ends the workout with a form, because its time has to be checked. */
    check: () => void;
    discard: (sessionId: string, asks?: boolean) => Promise<void>;
  };
  let { open, gym, action, changed, check, discard }: Props = $props();
  const MAX_REST_S = 900;
  const MORE_REST_S = 30;
  const USUAL_REST_S = 90;
  const place = router.screen;
  const sessionId = $derived(gym.sessionId);
  const paused = $derived(open.session.state === 'PAUSED');

  const at = $derived(
    Math.max(
      gym.exercises.findIndex(({ id }) => id === gym.currentExerciseId),
      0,
    ),
  );
  const shown = $derived(gym.exercises[at]);
  const upNext = $derived(nextOpen(gym, at));
  const completed = $derived(gym.exercises.filter(({ isComplete }) => isComplete).length);
  const isDone = $derived(upNext === undefined);

  /** The end of a rest is a moment. So it is right after the phone was locked, too. */
  let now = $state(Date.now());
  $effect(() => {
    if (gym.restEndsAtMs === null) return;
    now = Date.now();
    const timer = setInterval(() => (now = Date.now()), 250);
    return () => clearInterval(timer);
  });
  const left = $derived(
    gym.restEndsAtMs === null || paused ? 0 : Math.max(Math.ceil((gym.restEndsAtMs - now) / 1000), 0),
  );
  const resting = $derived(left > 0);
  const total = $derived.by(() => {
    const planned = lastSet(gym.exercises)?.exercise.restSeconds ?? USUAL_REST_S;
    const whole = gym.restEndsAtMs === null ? 0 : (gym.restEndsAtMs - untrack(() => Date.now())) / 1000;
    return Math.max(planned, whole, 1);
  });
  /** During a rest, the set before it, also when another exercise is shown already. */
  const mistaken = $derived(lastSet(resting ? gym.exercises : shown ? [shown] : []));

  onMount(() => {
    window.scrollTo(0, 0);
    void router.refocus();
  });
  /** What had the focus goes away with a rest, at its start and at its end. */
  $effect(() => {
    void [resting, paused, at];
    void router.refocus();
  });

  const keeping = new Action();
  const keep = (on: boolean) =>
    untrack(() => void keeping.readLast(async () => void (await call('screen_keep_on', { on }))));
  const keepsOn = $derived(settings.value.keepScreenOn && router.screen.id === place.id);
  $effect(() => {
    if (!keepsOn) return;
    keep(true);
    return () => keep(false);
  });

  const change = (work: () => Promise<GymWorkout>) =>
    action.run(async () => changed(withGym(open, await work())));
  const show = (workoutExerciseId: string) =>
    change(() => call('guided_show', { sessionId, workoutExerciseId }));
  const step = (by: number) => {
    const next = gym.exercises[at + by];
    if (next) void show(next.id);
  };
  const rest = (seconds: number) => change(() => call('gym_rest', { sessionId, seconds }));
  const undo = (setId: string) => change(() => call('gym_set_delete', { sessionId, setId }));
  const complete = () =>
    shown &&
    change(() =>
      call('guided_set_done', { sessionId, workoutExerciseId: shown.id, number: shown.sets.length + 1 }),
    );
  const pause = () =>
    action.run(async () =>
      changed(timed(await call(paused ? 'session_resume' : 'session_pause', { sessionId }))),
    );

  async function finish() {
    if (!gym.exercises.some(({ sets }) => sets.length)) {
      const choice = await router.ask({
        title: t('guided.nothing.title'),
        text: [t('guided.nothing.text')],
        choices: [
          { value: 'save', label: t('guided.nothing.save') },
          { value: 'discard', label: t('guided.discard'), danger: true },
        ],
      });
      if (choice === 'discard') return discard(sessionId, false);
      if (choice !== 'save') return;
    } else if (!isDone) {
      const text = t('guided.early.text', { done: completed, count: gym.exercises.length });
      const choices = [{ value: 'yes', label: t('guided.finish') }];
      if (!(await router.ask({ title: t('guided.early.title'), text: [text], choices }))) return;
    }
    if (open.session.timeUncertain || open.session.activeMs > LONG_MS) return check();
    await action.run(async () => {
      const { activity } = await call('session_finish', {
        sessionId,
        title: open.session.title,
        notes: null,
        activeMs: null,
        distanceM: null,
      });
      await router.close(place, { name: 'activity-view', id: activity.id, finished: true });
      fitness.changed();
    });
  }

  async function menu() {
    const choice = await router.ask({
      title: t('guided.menu'),
      text: [],
      choices: [
        {
          value: 'keep',
          label: t('guided.keepOn'),
          hint: t('guided.keepOn.hint'),
          chosen: settings.value.keepScreenOn,
        },
        { value: 'discard', label: t('guided.discard'), danger: true },
      ],
    });
    if (choice === 'keep')
      await action.run(() => settings.update({ keepScreenOn: !settings.value.keepScreenOn }));
    if (choice === 'discard') await discard(sessionId);
  }
</script>

{#snippet small(icon: IconName, label: string, short: string, onclick: () => unknown, off = false)}
  <button
    type="button"
    class="flex min-h-16 min-w-0 flex-1 press flex-col items-center justify-center gap-0.5 rounded-card bg-soft px-1 py-2 text-sm font-semibold aria-disabled:text-muted"
    aria-label={label}
    aria-disabled={off || action.busy || undefined}
    onclick={() => !off && !action.busy && onclick()}
  >
    <Icon name={icon} />
    <span class="max-w-full">{short}</span>
  </button>
{/snippet}

<main class="mx-auto flex w-full max-w-lg flex-1 flex-col gap-4 px-4">
  <header class="flex items-center gap-2 pt-3 [&_.icon-button]:bg-surface [&_.icon-button]:shadow-card">
    <IconButton icon="back" label={t('app.back')} onclick={() => void router.back()} />
    <div class="min-w-0 flex-1 text-center">
      <p class="text-lg font-semibold"><Clock {...open} /></p>
      <p class="text-sm text-muted">
        {t('guided.place', { number: at + 1, count: gym.exercises.length })}
      </p>
    </div>
    <IconButton icon="more" label={t('guided.menu')} onclick={() => void menu()} />
  </header>
  <!-- The same stands in words above it. -->
  <div class="flex gap-1.5" aria-hidden="true">
    {#each gym.exercises as exercise, i (exercise.id)}
      <span class="h-2 flex-1 overflow-hidden rounded-full bg-soft {i === at ? 'ring-2 ring-control' : ''}">
        <span
          class="block h-full rounded-full bg-accent transition-[width] duration-300 ease-soft"
          style:width="{share(exercise) * 100}%"
        ></span>
      </span>
    {/each}
  </div>
  <ErrorBox error={action.error ?? keeping.error} />

  {#if shown}
    {const name = $derived(exerciseName(shown.exercise))}
    {#key `${shown.id} ${resting}`}
      <div class="flex flex-1 animate-step flex-col gap-4">
        {#if resting}
          <Rest {left} {total} next={shown} />
        {:else}
          <ExerciseStage exercise={shown.exercise} />
          <div class="flex flex-col items-center gap-1 text-center">
            <p class="rounded-full bg-accent-soft px-3 py-1 text-sm font-medium text-accent-ink">
              {t(`muscle.${shown.exercise.muscleGroup}`)}
            </p>
            <h1
              tabindex="-1"
              class="leading-tight font-bold tracking-tight outline-none"
              style:font-size={limitedText(30, 36)}
            >
              {name}
            </h1>
            <p role="status" class="text-xl font-semibold">
              {#if paused}{t('session.paused')}
              {:else if isDone}{t('guided.allDone')}
              {:else if shown.isComplete}{t('guided.done')}
              {:else}{setLabel(shown)}{/if}
            </p>
            {#if shown.targetReps && !shown.isComplete}
              <p class="text-lg text-muted">
                {t('guided.planned', { reps: plural('gym.set.reps', shown.targetReps) })}
              </p>
            {/if}
          </div>
        {/if}
      </div>
    {/key}

    {#if !paused && (mistaken || shown.isComplete)}
      <div class="flex flex-wrap justify-center gap-x-2">
        {#if mistaken}
          <Button kind="quiet" icon="undo" busy={action.busy} onclick={() => undo(mistaken.id)}>
            {t('guided.undo')}
          </Button>
        {/if}
        {#if shown.isComplete && !resting}
          <Button kind="quiet" busy={action.busy} onclick={complete}>{t('guided.more')}</Button>
        {/if}
      </div>
    {/if}

    <!-- What is used during the workout lies at the thumb and stays there, also when large text makes the page
         longer than the screen. -->
    <div
      class="sticky bottom-0 -mx-4 flex flex-col gap-3 bg-linear-to-t from-ground from-90% to-transparent px-4 pt-3 pb-[max(0.75rem,env(safe-area-inset-bottom))]"
    >
      {#if paused}
        <Button kind="primary" size="huge" icon="play" busy={action.busy} onclick={pause}>
          {t('session.resume')}
        </Button>
      {:else if resting}
        <div class="grid grid-cols-[repeat(auto-fit,minmax(min(100%,8rem),1fr))] gap-3">
          <Button
            size="huge"
            busy={action.busy}
            onclick={() => rest(Math.min(left + MORE_REST_S, MAX_REST_S))}
          >
            {t('gym.rest.more')}
          </Button>
          <Button kind="primary" size="huge" busy={action.busy} onclick={() => rest(0)}>
            {t('guided.rest.skip')}
          </Button>
        </div>
      {:else if isDone}
        <Button kind="primary" size="huge" icon="done" busy={action.busy} onclick={finish}>
          {t('guided.finish')}
        </Button>
      {:else if shown.isComplete && upNext}
        <Button kind="primary" size="huge" busy={action.busy} onclick={() => show(upNext.id)}>
          {t('guided.goOn', { name: exerciseName(upNext.exercise) })}
        </Button>
      {:else}
        <Button kind="primary" size="huge" icon="done" busy={action.busy} onclick={complete}>
          {t('guided.complete')}
        </Button>
      {/if}
      <div class="flex gap-3">
        {@render small('back', t('guided.previous'), t('guided.previous.short'), () => step(-1), at === 0)}
        {#if !paused}
          {@render small('pause', t('session.pause'), t('session.pause'), pause)}
        {/if}
        {@render small(
          'next',
          t('guided.next'),
          t('guided.next.short'),
          () => step(1),
          at === gym.exercises.length - 1,
        )}
      </div>
    </div>
    <div class="flex flex-col pb-[calc(1rem+env(safe-area-inset-bottom))]">
      {#if !isDone || paused || resting}
        <Button size="large" busy={action.busy} onclick={finish}>{t('guided.finish')}</Button>
      {/if}
    </div>
  {/if}
</main>
