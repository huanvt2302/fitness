<script lang="ts">
  import { untrack } from 'svelte';

  import type { Action } from '../../lib/action.svelte';
  import Button from '../../lib/components/Button.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Form from '../../lib/components/Form.svelte';
  import SavedNow from '../../lib/components/SavedNow.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { Changes } from '../../lib/changes';
  import type { Draft } from '../../lib/draft.svelte';
  import { fieldText, isOutdated } from '../../lib/errors';
  import { t } from '../../lib/i18n';
  import { commandError, type ActivityType, type MyProfile } from '../../lib/ipc';
  import { me } from '../../lib/me.svelte';
  import { notice } from '../../lib/notice.svelte';
  import { posts } from '../../lib/posts.svelte';
  import { router } from '../../lib/router.svelte';
  import { savePicture } from './picture';

  /** `busy`: the chosen picture is being saved. */
  type Props = { profile: MyProfile; draft: Draft; action: Action; busy: boolean };
  let { profile, draft, action, busy }: Props = $props();

  const types: ActivityType[] = ['GYM', 'RUNNING', 'WALKING', 'CYCLING', 'SWIMMING', 'OTHER'];
  // The typed text stays when the profile changes, for example after a new picture.
  const start = untrack(() => profile);
  const details = ({ displayName, bio, preferredActivities }: MyProfile) => ({
    displayName,
    bio: bio ?? '',
    preferredActivities,
  });
  let { displayName, bio, preferredActivities } = $state(details(start));
  const changes = new Changes(details(start));
  /** The one of the profile that the person saw here. */
  let { wordsRevision } = start;
  /** The profile that the server has, after it had changed and nothing was saved. */
  let changed = $state.raw<MyProfile>();
  const savedNow = $derived.by(() => {
    if (!changed) return [];
    const saved = details(changed);
    const lines: string[] = [];
    if (saved.displayName !== displayName) lines.push(t('profile.savedName', { text: saved.displayName }));
    if (saved.bio !== bio)
      lines.push(saved.bio ? t('profile.savedBio', { text: saved.bio }) : t('profile.savedNoBio'));
    if (String(saved.preferredActivities) !== String(preferredActivities)) {
      const names = saved.preferredActivities.map((type) => t(`activity.${type}`)).join(', ');
      lines.push(names ? t('profile.savedActivities', { names }) : t('profile.savedNoActivities'));
    }
    return lines;
  });

  /** What the person changed stays, and the rest follows the server. */
  function follow(now: MyProfile) {
    ({ wordsRevision } = now);
    ({ displayName, bio, preferredActivities } = changes.follow(details(now), {
      displayName,
      bio,
      preferredActivities,
    }));
  }

  const save = () =>
    action.run(async () => {
      const screen = router.screen;
      changed = undefined;
      try {
        const words = changes.of({ displayName, bio, preferredActivities });
        follow(await me.update({ ...words, wordsRevision }));
      } catch (error) {
        if (isOutdated(commandError(error))) {
          if (screen !== router.screen) notice.show(t('edit.late'));
          // Without the current profile, saving again is refused again.
          if (me.profile && me.profile.wordsRevision !== wordsRevision) follow((changed = me.profile));
        }
        throw error;
      }
      // It was chosen on the same screen, so it is saved too.
      if (draft.picture) await savePicture(draft);
      // Open lists of one's own posts still show the old name.
      posts.changed();
      await router.close(screen);
      notice.show(t('app.saved'));
    });
</script>

<Section title={t('profile.details')}>
  <Form {action} shown={['displayName', 'bio']} onsubmit={save}>
    <SavedNow lines={savedNow} />
    <Field
      label={t('new.displayName')}
      hint={t('new.displayName.hint')}
      bind:value={displayName}
      error={fieldText(action.error, 'displayName')}
      autocomplete="nickname"
    />
    <Field
      label={t('profile.bio')}
      hint={t('profile.bio.hint')}
      bind:value={bio}
      error={fieldText(action.error, 'bio')}
      multiline
    />
    <fieldset class="flex flex-col">
      <legend class="mb-1.5 font-semibold">{t('person.activities')}</legend>
      {#each types as type (type)}
        <label class="flex min-h-12 items-center gap-3">
          <input
            type="checkbox"
            class="size-6 shrink-0 accent-accent"
            value={type}
            bind:group={preferredActivities}
          />
          <span class="min-w-0">{t(`activity.${type}`)}</span>
        </label>
      {/each}
    </fieldset>
    <Button kind="primary" type="submit" busy={action.busy || busy}>{t('app.save')}</Button>
  </Form>
</Section>
