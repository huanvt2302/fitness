import { call } from './ipc';

const PAUSE_MS = 60_000;

/** The number on the bell. The app asks only while it is open. */
class Notifications {
  unread = $state(0);
  #asked = -Infinity;
  #turn = 0;

  /** At most once a minute. An error changes nothing. */
  check = async () => {
    if (Date.now() - this.#asked < PAUSE_MS) return;
    this.#asked = Date.now();
    const turn = ++this.#turn;
    const answer = await call('notification_unread').catch(() => undefined);
    if (answer && turn === this.#turn) this.unread = answer.count;
  };

  /** Everything up to this moment was on the screen. */
  async seen(untilMs: number) {
    const turn = ++this.#turn;
    await call('notification_seen', { untilMs });
    if (turn === this.#turn) this.unread = 0;
  }

  reset() {
    this.#turn++;
    this.#asked = -Infinity;
    this.unread = 0;
  }
}

export const notifications = new Notifications();
