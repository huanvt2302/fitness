<script lang="ts">
  import { untrack } from 'svelte';

  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Checkbox from '../../lib/components/Checkbox.svelte';
  import ErrorBox from '../../lib/components/ErrorBox.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Select from '../../lib/components/Select.svelte';
  import { fieldText } from '../../lib/errors';
  import { fitness } from '../../lib/fitness.svelte';
  import { formatNumber, t } from '../../lib/i18n';
  import { call, type AiModel, type AiProvider, type AiSettings } from '../../lib/ipc';
  import { notice } from '../../lib/notice.svelte';
  import { readNumber, wrong } from '../../lib/values';

  type Props = { settings: AiSettings; saved: (settings: AiSettings) => void };
  let { settings, saved }: Props = $props();
  const start = untrack(() => settings);

  const PROVIDERS: AiProvider[] = ['GOOGLE', 'ANTHROPIC', 'OPENAI', 'COMPATIBLE'];
  const action = new Action();
  const listing = new Action();
  const testing = new Action();
  let isOn = $state(start.isOn);
  let provider = $state<AiProvider>(start.provider);
  let address = $state(start.address);
  /** Only here until it is saved. The server never sends a key back. */
  let apiKey = $state('');
  let model = $state(start.model);
  let models = $state.raw<AiModel[]>([]);
  let dailyLimit = $state(String(start.dailyLimit));
  let answered = $state<string>();

  const place = $derived(provider === 'COMPATIBLE' ? address.trim() : '');
  /** A saved key belongs to one provider at one address. */
  const hasKey = $derived(
    settings.keyEnd !== null && provider === settings.provider && place === settings.address,
  );
  const keyHint = $derived(
    hasKey
      ? settings.keyEnd
        ? t('ai.key.saved', { end: settings.keyEnd })
        : t('ai.key.saved.short')
      : !settings.isKeyReadable
        ? t('ai.key.unreadable')
        : t(`ai.key.${provider}`),
  );
  const choices = $derived([
    ...(models.some(({ id }) => id === model)
      ? []
      : [{ value: model, label: model || t('ai.model.choose') }]),
    ...models.map(({ id, name }) => ({ value: id, label: name && name !== id ? `${name} (${id})` : id })),
  ]);

  function another(chosen: AiProvider) {
    provider = chosen;
    models = [];
    model = chosen === settings.provider ? settings.model : '';
    apiKey = '';
    answered = undefined;
  }

  const list = () =>
    listing.run(async () => {
      models = await call('ai_models', { provider, address: place, apiKey: apiKey.trim() || null });
    });

  const save = () =>
    action.run(async () => {
      const limit = readNumber(dailyLimit, 'dailyLimit');
      if (limit === null) throw wrong('dailyLimit', 'required');
      const now = await call('ai_settings_save', {
        isOn,
        provider,
        address: place,
        model: model.trim(),
        apiKey: apiKey.trim() || null,
        dailyLimit: limit,
      });
      apiKey = '';
      answered = undefined;
      saved(now);
      // The screen of the coach may be open below this one.
      fitness.changed();
      notice.show(t('app.saved'));
    });

  const test = () =>
    testing.run(async () => {
      answered = undefined;
      const { ms } = await call('ai_test');
      answered = t('ai.test.done', { seconds: formatNumber(ms / 1000, 1) });
    });
</script>

<Form {action} shown={['address', 'apiKey', 'model', 'dailyLimit']} onsubmit={save}>
  <Select
    label={t('ai.provider')}
    options={PROVIDERS.map((value) => ({ value, label: t(`ai.provider.${value}`) }))}
    bind:value={() => provider, another}
  />
  {#if provider === 'GOOGLE'}<p>{t('ai.google.paid')}</p>{/if}
  {#if provider === 'COMPATIBLE'}
    <Field
      label={t('ai.address')}
      hint={t('ai.address.hint')}
      bind:value={address}
      error={fieldText(action.error ?? listing.error, 'address')}
      inputmode="url"
      plain
    />
  {/if}
  <Field
    label={t('ai.key')}
    hint={keyHint}
    type="password"
    autocomplete="off"
    bind:value={apiKey}
    error={fieldText(action.error ?? listing.error, 'apiKey')}
    plain
  />
  <ErrorBox error={listing.error} shown={['address', 'apiKey']} />
  <Button icon="refresh" busy={listing.busy} onclick={list}>{t('ai.models')}</Button>
  {#if models.length}
    <Select
      label={t('ai.model')}
      options={choices}
      bind:value={model}
      error={fieldText(action.error, 'model')}
    />
  {:else}
    <Field
      label={t('ai.model')}
      hint={t('ai.model.hint')}
      bind:value={model}
      error={fieldText(action.error, 'model')}
      plain
    />
  {/if}
  <Field
    label={t('ai.limit')}
    hint={t('ai.limit.hint')}
    bind:value={dailyLimit}
    error={fieldText(action.error, 'dailyLimit')}
    inputmode="numeric"
  />
  <Checkbox label={t('ai.on')} bind:checked={isOn} />
  <Button kind="primary" type="submit" busy={action.busy}>{t('app.save')}</Button>
</Form>
{#if settings.keyEnd !== null && settings.model}
  <ErrorBox error={testing.error} />
  <Button busy={testing.busy} onclick={test}>{t('ai.test')}</Button>
  <p role="status">{answered ?? ''}</p>
{/if}
