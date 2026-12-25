import { onDestroy } from 'svelte';

import { Action } from './action.svelte';
import { t } from './i18n';
import { call, type MediaDraft } from './ipc';

/** One chosen picture that belongs to a screen. Its file goes away with the screen unless it was used. */
export class Draft {
  picture = $state.raw<MediaDraft | null>(null);
  action = new Action();
  #from = $state<'media_pick' | 'media_capture'>();
  #closed = false;

  constructor() {
    onDestroy(() => {
      this.#closed = true;
      this.discard();
    });
  }

  get errorText(): string | undefined {
    const missing = this.action.error?.code === 'CAPABILITY_UNAVAILABLE';
    return missing && this.#from === 'media_capture' ? t('compose.noCamera') : undefined;
  }

  /** Closing Android's picker answers `null` and changes nothing. */
  choose = (from: 'media_pick' | 'media_capture') =>
    this.action.run(async () => {
      this.#from = from;
      const chosen = await call(from);
      if (!chosen) return;
      this.discard();
      this.picture = chosen;
      if (this.#closed) this.discard();
    });

  discard = () => {
    if (this.picture) void drop(this.picture.draftId);
    this.picture = null;
  };

  /** The picture now belongs to a post or profile, so its file must stay. */
  release() {
    this.picture = null;
  }
}

/** A file that could not be deleted is removed by Rust at the next start. */
const drop = (draftId: string) => call('media_discard', { draftId }).catch(() => undefined);
