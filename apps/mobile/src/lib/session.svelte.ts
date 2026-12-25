import { hasField } from './errors';
import { groups } from './groups.svelte';
import { t, type MessageKey } from './i18n';
import { call, type AppEvent, type AppStatus, type IpcError, type SessionState } from './ipc';
import { me } from './me.svelte';
import { notice } from './notice.svelte';
import { notifications } from './notifications.svelte';
import { people } from './people.svelte';
import { posts } from './posts.svelte';
import { router } from './router.svelte';

const REASON: Partial<Record<AppEvent, MessageKey>> = {
  SESSION_ENDED: 'auth.ended',
  ACCOUNT_DELETING: 'auth.deleting',
  DELETION_REFUSED: 'auth.deletionRefused',
};

class Session {
  status = $state.raw<AppStatus>();
  #last: Promise<unknown> = Promise.resolve();

  load = () =>
    this.#inTurn(async () => {
      this.status = await call('app_status');
    });

  /** After a command that changed the state. Rust may have reported the change already. */
  enter = (state: SessionState) =>
    this.#inTurn(async () => {
      if (state === this.status?.session) return;
      const status = await call('app_status').catch(() => this.status);
      if (status) await this.#open({ ...status, session: state });
    });

  /** After Rust reported a change that no command here may have caused. */
  follow = (event: AppEvent) =>
    this.#inTurn(async () => {
      const now = await call('app_status').catch(() => undefined);
      if (!now) return;
      if (now.session !== this.status?.session) await this.#open(now);
      const reason = REASON[event];
      // Someone who has signed in again needs no reason why the session before ended.
      if (reason && (event === 'DELETION_REFUSED' || now.session === 'SIGNED_OUT')) notice.show(t(reason));
    });

  /** Asks Rust again when an error can mean that the session ended by itself. */
  async endedBy(error: IpcError): Promise<boolean> {
    const deleting = hasField(error, 'account', 'deleting');
    if (!deleting && error.code !== 'UNAUTHENTICATED') return false;
    const before = this.status?.session;
    return this.#inTurn(async () => {
      const now = await call('app_status').catch(() => undefined);
      if (!now || now.session === before) return false;
      // Otherwise Rust has reported it, with the reason.
      if (now.session !== this.status?.session) {
        await this.#open(now);
        if (now.session === 'SIGNED_OUT') notice.show(t(deleting ? 'auth.deleting' : 'auth.ended'));
      }
      return true;
    });
  }

  /** Opens the first screen of another state, and forgets what the screens knew about the person before. */
  async #open(status: AppStatus) {
    await router.home();
    me.reset();
    people.reset();
    posts.reset();
    groups.reset();
    notifications.reset();
    notice.clear();
    this.status = status;
  }

  /** One at a time, because a report, an answer and an error can all be about the same change. */
  #inTurn<T>(work: () => Promise<T>): Promise<T> {
    const done = this.#last.then(work);
    this.#last = done.catch(() => undefined);
    return done;
  }
}

export const session = new Session();
