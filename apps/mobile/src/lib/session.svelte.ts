import { hasField } from './errors';
import { t } from './i18n';
import { call, type AppStatus, type IpcError, type SessionState } from './ipc';
import { me } from './me.svelte';
import { notice } from './notice.svelte';
import { people } from './people.svelte';
import { posts } from './posts.svelte';
import { router } from './router.svelte';

class Session {
  status = $state.raw<AppStatus>();

  async load() {
    this.status = await call('app_status');
  }

  /** Opens the first screen of another state, and forgets what the screens knew about the person before. */
  async enter(state: SessionState) {
    await router.home();
    me.reset();
    people.reset();
    posts.reset();
    notice.clear();
    const status = await call('app_status').catch(() => this.status);
    if (status) this.status = { ...status, session: state };
  }

  /** Asks Rust again when an error can mean that the session ended by itself. */
  async endedBy(error: IpcError): Promise<boolean> {
    const deleting = hasField(error, 'account', 'deleting');
    if (!deleting && error.code !== 'UNAUTHENTICATED') return false;
    const before = this.status?.session;
    const now = await call('app_status').catch(() => undefined);
    if (!now || now.session === before) return false;
    await this.enter(now.session);
    if (now.session === 'SIGNED_OUT') notice.show(t(deleting ? 'auth.deleting' : 'auth.ended'));
    return true;
  }
}

export const session = new Session();
