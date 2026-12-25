<script lang="ts">
  import type { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import { fieldText } from '../../lib/errors';
  import { t } from '../../lib/i18n';
  import { readNumber, readThousands, wrong } from '../../lib/values';

  type Props = {
    action: Action;
    reps: string;
    weight: string;
    label: string;
    /** The label for TalkBack, when several buttons of a screen look the same. */
    spoken?: string;
    save: (reps: number, weightG: number | null) => Promise<void>;
  };
  let { action, reps = $bindable(), weight = $bindable(), label, spoken, save }: Props = $props();

  const submit = () =>
    action.run(async () => {
      const count = readNumber(reps, 'reps');
      if (count === null) throw wrong('reps', 'required');
      await save(count, readThousands(weight, 'weightG'));
    });
</script>

<Form {action} shown={['reps', 'weightG']} onsubmit={submit}>
  <div class="grid grid-cols-[repeat(auto-fit,minmax(8rem,1fr))] gap-3">
    <Field
      label={t('gym.reps')}
      bind:value={reps}
      error={fieldText(action.error, 'reps')}
      inputmode="numeric"
    />
    <Field
      label={t('gym.weight')}
      bind:value={weight}
      error={fieldText(action.error, 'weightG')}
      inputmode="decimal"
    />
  </div>
  <Button kind="primary" type="submit" icon="done" busy={action.busy} aria-label={spoken}>{label}</Button>
</Form>
