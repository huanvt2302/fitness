import type { Language } from '../ipc';
import { activity } from './activity';
import { auth } from './auth';
import { common } from './common';
import { fields } from './fields';
import { friends } from './friends';
import { posts } from './posts';
import { settings } from './settings';

export const parts = { common, fields, auth, friends, posts, settings, activity };

const en = {
  ...common.en,
  ...fields.en,
  ...auth.en,
  ...friends.en,
  ...posts.en,
  ...settings.en,
  ...activity.en,
};

export type MessageKey = keyof typeof en;

const vi: Record<MessageKey, string> = {
  ...common.vi,
  ...fields.vi,
  ...auth.vi,
  ...friends.vi,
  ...posts.vi,
  ...settings.vi,
  ...activity.vi,
};

export const messages = { en, vi };
export type Locale = keyof typeof messages;

export function pickLocale(languages: readonly string[]): Locale {
  return languages[0]?.toLowerCase().startsWith('vi') ? 'vi' : 'en';
}

let locale = $state<Locale>(pickLocale(navigator.languages));

/** TalkBack chooses its voice from the `lang` attribute. */
export function useLanguage(language: Language) {
  locale = language === 'SYSTEM' ? pickLocale(navigator.languages) : language === 'VI' ? 'vi' : 'en';
  document.documentElement.lang = locale;
}

type Values = Record<string, string | number>;

/** Screens that call this are drawn again when the language changes. */
export function t(key: MessageKey, values: Values = {}): string {
  return messages[locale][key].replace(/\{(\w+)\}/g, (_, name: string) => String(values[name] ?? ''));
}

type Counted = 'signOut.unsent' | 'post.comments';

export function plural(key: Counted, count: number): string {
  const form = new Intl.PluralRules(locale).select(count) === 'one' ? 'one' : 'other';
  return t(`${key}.${form}`, { count });
}

/** Keys that come from Rust are checked at run time. */
export function isMessageKey(key: string): key is MessageKey {
  return Object.hasOwn(en, key);
}

export function translateKey(key: string): string {
  return t(isMessageKey(key) ? key : 'error.internal');
}

export function formatTime(ms: number): string {
  return new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'short' }).format(ms);
}
