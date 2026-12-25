import { isUnclear } from './errors';
import { call, commandError, type MyProfile, type UpdateProfileRequest } from './ipc';

const UNCHANGED: UpdateProfileRequest = {
  displayName: null,
  bio: null,
  preferredActivities: null,
  searchable: null,
  defaultVisibility: null,
};

/** The signed-in person's own profile, as the server last confirmed it. */
class Me {
  profile = $state.raw<MyProfile>();
  savedAtMs = $state<number | null>(null);
  /** The server may have other values: the answer to a change was lost, or reading failed. */
  unsure = $state(false);
  #clock = 0;
  /** When the question was asked whose answer is shown, or when the profile changed here. */
  #known = 0;
  /** Changes when another person can be signed in. */
  #person = 0;

  /** An answer can arrive late. It never replaces what was asked or changed after its question. */
  async load() {
    const asked = ++this.#clock;
    try {
      const own = await call('profile_me');
      if (asked < this.#known) return;
      this.#known = asked;
      this.profile = own.profile;
      this.savedAtMs = own.savedAtMs;
      // The copy on the phone does not know a change whose answer was lost.
      if (own.savedAtMs === null) this.unsure = false;
    } catch (error) {
      if (asked >= this.#known) this.unsure = true;
      throw error;
    }
  }

  update = (changes: Partial<UpdateProfileRequest>) =>
    this.#change(call('profile_update', { ...UNCHANGED, ...changes }));

  /** `null` removes the picture. */
  setAvatar = (draftId: string | null) => this.#change(call('profile_set_avatar', { draftId }));

  set(profile: MyProfile) {
    this.#known = ++this.#clock;
    this.profile = profile;
    this.savedAtMs = null;
    this.unsure = false;
  }

  reset() {
    this.#person++;
    this.#known = ++this.#clock;
    this.profile = undefined;
    this.savedAtMs = null;
    this.unsure = false;
  }

  async #change(command: Promise<MyProfile>) {
    const asked = ++this.#clock;
    const person = this.#person;
    try {
      const profile = await command;
      if (person !== this.#person) return;
      const crossed = asked < this.#known;
      this.set(profile);
      // What was learned in the meantime can be newer than the answer.
      if (crossed) await this.#readAgain();
    } catch (error) {
      if (person === this.#person && isUnclear(commandError(error))) await this.#readAgain();
      throw error;
    }
  }

  /** Until the server answers, its values are not known. */
  async #readAgain() {
    this.#known = ++this.#clock;
    this.unsure = true;
    await this.load().catch(() => undefined);
  }
}

export const me = new Me();
