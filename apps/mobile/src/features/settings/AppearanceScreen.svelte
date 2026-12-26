<script lang="ts">
  import LinkRows from '../../lib/components/LinkRows.svelte';
  import Screen from '../../lib/components/Screen.svelte';
  import { t } from '../../lib/i18n';
  import { session } from '../../lib/session.svelte';
  import Appearance from './Appearance.svelte';
</script>

<Screen title={t('settings.appearance')}>
  <Appearance />
  <!-- Before signing in there is nothing to show in it. -->
  {#if session.status?.session === 'SIGNED_IN'}
    <LinkRows rows={[{ label: t('widget.title'), icon: 'feed', route: { name: 'widget' } }]} />
  {/if}
</Screen>
