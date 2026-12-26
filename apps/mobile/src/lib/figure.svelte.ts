import { call, type PersonalProfile, type Sex } from './ipc';

/** Whom the pictures of the exercises show. */
class Figure {
  sex = $state<Sex | null>(null);

  tell = (profile: PersonalProfile) => void (this.sex = profile.sex);

  /** Without an answer the pictures stay as they are. */
  load = async () => {
    const view = await call('personal_get').catch(() => undefined);
    if (view) this.tell(view.profile);
    return view;
  };
}

export const figure = new Figure();
