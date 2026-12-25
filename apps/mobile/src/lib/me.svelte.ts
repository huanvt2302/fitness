import { isOutdated, isUnclear } from './errors';
import { call, commandError, type MyProfile, type PostVisibility, type UpdateProfileRequest } from './ipc';

const UNCHANGED: UpdateProfileRequest = {
  wordsRevision: null,
  displayName: null,
  bio: null,
  preferredActivities: null,
  privacyRevision: null,
  searchable: null,
  defaultVisibility: null,
};

/** The signed-in person's own profile, as the server last confirmed it. */
class Me {
  profile = $state.raw<MyProfile>();
  savedAtMs = $state<number | null>(null);
  /** The server may have other values: a change is not answered yet, or reading failed. */
  unsure = $state(false);
  #clock = 0;
  /** When the question was asked whose answer is shown, or when the profile changed here. */
  #known = 0;
  /** Changes when another person can be signed in. */
  #person = 0;
  /** Privacy choices on this page that have not ended. Rust does not know the ones that still wait here. */
  #choosing = $state(0);

  /**
   * Where a new post starts. Only a default that is known counts, and only while no choice waits. Otherwise the
   * real one can be narrower.
   */
  get startAudience(): PostVisibility {
    const sure = !this.unsure && this.savedAtMs === null && this.#choosing === 0;
    return (sure && this.profile?.defaultVisibility) || 'ONLY_ME';
  }

  /** More choices are being saved than the `own` ones of a screen: it was opened again, and shows old values. */
  isChoosing = (own: number) => this.#choosing > own;

  /** `work` saves privacy choices, also after the person has left their screen. */
  async choosing<T>(work: () => Promise<T>): Promise<T> {
    this.#choosing++;
    try {
      return await work();
    } finally {
      this.#choosing--;
    }
  }

  /** An answer can arrive late. It never replaces what was asked or changed after its question. */
  async load() {
    const asked = ++this.#clock;
    try {
      const own = await call('profile_me');
      if (asked < this.#known) return;
      this.#known = asked;
      this.profile = own.profile;
      this.savedAtMs = own.savedAtMs;
      // The copy on the phone does not know words whose answer was lost.
      if (own.savedAtMs === null || !own.privacyKnown) this.unsure = !own.privacyKnown;
    } catch (error) {
      if (asked >= this.#known) this.unsure = true;
      throw error;
    }
  }

  /** The revisions are the ones of the profile that the person saw when they decided. */
  update = (changes: Partial<UpdateProfileRequest>) =>
    this.#change(
      call('profile_update', { ...UNCHANGED, ...changes }),
      (changes.searchable ?? changes.defaultVisibility ?? null) !== null,
    );

  /** `null` removes the picture. */
  setAvatar = (draftId: string | null) => this.#change(call('profile_set_avatar', { draftId }), false);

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

  /** `settles`: after it was saved, no earlier privacy choice can take effect any more. */
  async #change(command: Promise<MyProfile>, settles: boolean): Promise<MyProfile> {
    const asked = ++this.#clock;
    const person = this.#person;
    try {
      const profile = await command;
      if (person !== this.#person) return profile;
      const stillUnsure = this.unsure && !settles;
      const crossed = asked < this.#known;
      this.set(profile);
      // What was learned in the meantime can be newer than the answer.
      if (crossed || stillUnsure) await this.#readAgain();
      return profile;
    } catch (error) {
      const detail = commandError(error);
      if (person === this.#person && (isUnclear(detail) || isOutdated(detail))) await this.#readAgain();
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
