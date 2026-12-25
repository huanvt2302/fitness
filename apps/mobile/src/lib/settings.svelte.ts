import { useLanguage } from './i18n';
import { call, type Settings } from './ipc';

const FOLLOW_PHONE: Settings = { language: 'SYSTEM', theme: 'SYSTEM' };

/** Language and theme belong to the phone, not to an account. */
class PhoneSettings {
  value = $state.raw(FOLLOW_PHONE);
  #dark = matchMedia('(prefers-color-scheme: dark)');

  /** Runs before the first screen, so nothing changes color or language after it appears. */
  async start() {
    this.#dark.addEventListener('change', this.#apply);
    addEventListener('languagechange', this.#apply);
    this.#apply();
    // Without readable settings the app follows the phone.
    this.#set(await call('settings_get').catch(() => FOLLOW_PHONE));
  }

  async update(changes: Partial<Settings>) {
    this.#set(await call('settings_update', { ...this.value, ...changes }));
  }

  #set(value: Settings) {
    this.value = value;
    this.#apply();
  }

  #apply = () => {
    const { language, theme } = this.value;
    const dark = theme === 'SYSTEM' ? this.#dark.matches : theme === 'DARK';
    document.documentElement.dataset.theme = dark ? 'dark' : 'light';
    useLanguage(language);
  };
}

export const settings = new PhoneSettings();
