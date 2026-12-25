<script lang="ts">
  import { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Empty from '../../lib/components/Empty.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { fieldText } from '../../lib/errors';
  import { t } from '../../lib/i18n';
  import { call, type Person } from '../../lib/ipc';
  import { people } from '../../lib/people.svelte';
  import PersonRow from './PersonRow.svelte';

  const action = new Action();
  let query = $state('');
  let found = $state.raw<Person[]>();
  let searched = '';
  /** Only the answer to the newest search is shown. */
  let turn = 0;

  /** Sent only on request: a search for every letter would use up the limit. */
  const search = () =>
    action.run(async () => {
      searched = query;
      found = undefined;
      const asked = ++turn;
      const list = await call('friends_search', { query: searched });
      if (asked === turn) found = list;
    });

  /** After a change on a person's screen, the same search shows the new relationship. */
  let version = people.version;
  $effect(() => {
    if (people.version === version) return;
    version = people.version;
    const asked = ++turn;
    const show = (list?: Person[]) => {
      if (asked === turn) found = list;
    };
    call('friends_search', { query: searched }).then(show, () => show());
  });
</script>

<Screen title={t('search.title')}>
  <Form {action} shown={['query']} onsubmit={search}>
    <Field
      label={t('search.label')}
      hint={t('search.hint')}
      bind:value={query}
      error={fieldText(action.error, 'query')}
      type="search"
      enterkeyhint="search"
      plain
    />
    <Button kind="primary" type="submit" icon="search" busy={action.busy}>{t('search.action')}</Button>
  </Form>
  <div role="status">
    {#if found && !found.length}<Empty text={t('search.empty')} />{/if}
  </div>
  {#if found?.length}
    <Section title="{t('search.results')} ({found.length})">
      <ul class="overflow-hidden rounded-2xl border border-line bg-surface">
        {#each found as person (person.user.id)}<PersonRow {person} />{/each}
      </ul>
    </Section>
  {/if}
</Screen>
