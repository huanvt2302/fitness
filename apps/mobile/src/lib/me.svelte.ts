import { call, type MyProfile, type UpdateProfileRequest } from './ipc';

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

  async load() {
    const own = await call('profile_me');
    this.profile = own.profile;
    this.savedAtMs = own.savedAtMs;
  }

  async update(changes: Partial<UpdateProfileRequest>) {
    this.set(await call('profile_update', { ...UNCHANGED, ...changes }));
  }

  set(profile: MyProfile) {
    this.profile = profile;
    this.savedAtMs = null;
  }

  reset() {
    this.profile = undefined;
    this.savedAtMs = null;
  }
}

export const me = new Me();
