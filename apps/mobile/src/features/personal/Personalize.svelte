<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Form from '../../lib/components/Form.svelte';
  import IconButton from '../../lib/components/IconButton.svelte';
  import Loaded from '../../lib/components/Loaded.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { fitness, Source } from '../../lib/fitness.svelte';
  import { t } from '../../lib/i18n';
  import { call, type PersonalProfile, type PersonalStep } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { router } from '../../lib/router.svelte';
  import { askForNotifications } from '../plan/reminders';
  import { changes, NOTHING, read, type PersonalForm } from './form';
  import Result from './Result.svelte';
  import StepFields from './StepFields.svelte';
  import { following, STEPS } from './steps';

  type Props = {
    step: PersonalStep;
    queue?: PersonalStep[] | undefined;
    total?: number | undefined;
  };
  let { step, queue, total = 1 }: Props = $props();

  const action = new Action();
  let form = $state<PersonalForm>();
  const source = new Source(async () => {
    const view = await call('personal_get');
    // Typed text stays when something else changes the records.
    form ??= read(view.profile);
    // Opened for the first time, so it does not open by itself again.
    if (view.step === null && !queue) {
      const { profile, isFinished } = view;
      await call('personal_save', { profile, step, isFinished });
    }
    return view;
  });

  const count = $derived(queue ? total : STEPS.length);
  const at = $derived(queue ? total - queue.length : STEPS.indexOf(step) + 1);
  const single = $derived(queue !== undefined && total === 1);

  /** Saves what `values` tells, together with the newest other values, and goes on. */
  const save = (values: () => Partial<PersonalProfile>) =>
    action.run(async () => {
      const screen = router.screen;
      const own = values();
      const view = await call('personal_get');
      const next = queue ? (view.step ?? 'GOALS') : following(step);
      await call('personal_save', {
        profile: { ...view.profile, ...own },
        step: next,
        isFinished: view.isFinished || next === 'RESULT',
      });
      if (own.reminderMinutes) await askForNotifications();
      if (screen !== router.screen) return;
      const [first, ...rest] = queue ?? [];
      if (!queue) await router.push({ name: 'personalize', step: next });
      else if (first) await router.push({ name: 'personalize', step: first, queue: rest, total });
      else await leave();
      fitness.changed();
    });

  /** Closes all steps that are open, and only them. */
  async function leave() {
    let count = 0;
    while (router.stack.at(-1 - count)?.route.name === 'personalize') count += 1;
    if (queue) notice.show(t('app.saved'));
    await router.back(count);
  }

  const none = () =>
    save(() => {
      form = read(NOTHING);
      return { ...changes(step, form), ...(step === 'EQUIPMENT' ? { minutes: null } : {}) };
    });
</script>

<Screen title={t(`personal.${step}`)}>
  {#snippet actions()}
    {#if !single && step !== 'RESULT'}
      <IconButton icon="close" label={t('personal.later')} onclick={() => void leave()} />
    {/if}
  {/snippet}
  {#if step === 'RESULT'}
    <Result done={leave} />
  {:else}
    {#if !single}
      <div class="flex flex-col gap-2">
        <p class="text-sm font-medium text-muted">{t('personal.progress', { at, total: count })}</p>
        <div class="flex gap-1.5" aria-hidden="true">
          {#each { length: count }, i (i)}
            <span class="h-1.5 flex-1 rounded-full {i < at ? 'bg-accent' : 'bg-soft'}"></span>
          {/each}
        </div>
      </div>
    {/if}
    <p class="text-muted">{t(`personal.${step}.why`)}</p>
    <Loaded {source}>
      {#if form}
        <Form
          {action}
          shown={['age', 'heightCm', 'bodyWeightG', 'minutes', 'weekdays', 'localTime']}
          onsubmit={() => save(() => (form ? changes(step, form) : {}))}
        >
          <StepFields {step} bind:form {action} />
          <Button kind="primary" type="submit" busy={action.busy}>
            {t(queue && !queue.length ? 'app.save' : 'personal.next')}
          </Button>
          {#if !queue}
            <Button kind="quiet" busy={action.busy} onclick={() => save(() => ({}))}>
              {t('personal.skip')}
            </Button>
          {:else if single && step !== 'HEALTH'}
            <Button kind="quiet" busy={action.busy} onclick={none}>{t('personal.remove')}</Button>
          {/if}
        </Form>
      {/if}
    </Loaded>
  {/if}
</Screen>
