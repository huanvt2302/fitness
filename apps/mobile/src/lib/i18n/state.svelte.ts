import type { Language } from '../ipc';
import { activity } from './activity';
import { auth } from './auth';
import { coach } from './coach';
import { common } from './common';
import { companion } from './companion';
import { data } from './data';
import { fields } from './fields';
import { friends } from './friends';
import { groups } from './groups';
import { guided } from './guided';
import { gym } from './gym';
import { health } from './health';
import { journey } from './journey';
import { personal } from './personal';
import { plan } from './plan';
import { posts } from './posts';
import { progress } from './progress';
import { run } from './run';
import { settings } from './settings';
import { training } from './training';

export const parts = {
  common,
  fields,
  auth,
  friends,
  posts,
  settings,
  activity,
  gym,
  guided,
  plan,
  progress,
  health,
  run,
  data,
  groups,
  journey,
  training,
  coach,
  personal,
  companion,
};

const en = {
  ...common.en,
  ...fields.en,
  ...auth.en,
  ...friends.en,
  ...posts.en,
  ...settings.en,
  ...activity.en,
  ...gym.en,
  ...guided.en,
  ...plan.en,
  ...progress.en,
  ...health.en,
  ...run.en,
  ...data.en,
  ...groups.en,
  ...journey.en,
  ...training.en,
  ...coach.en,
  ...personal.en,
  ...companion.en,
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
  ...gym.vi,
  ...guided.vi,
  ...plan.vi,
  ...progress.vi,
  ...health.vi,
  ...run.vi,
  ...data.vi,
  ...groups.vi,
  ...journey.vi,
  ...training.vi,
  ...coach.vi,
  ...personal.vi,
  ...companion.vi,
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

/** The language on the screen, for texts that the AI coach writes. */
export const currentLanguage = (): 'EN' | 'VI' => (locale === 'vi' ? 'VI' : 'EN');

type Values = Record<string, string | number>;

/** Screens that call this are drawn again when the language changes. */
export function t(key: MessageKey, values: Values = {}): string {
  return messages[locale][key].replace(/\{(\w+)\}/g, (_, name: string) => String(values[name] ?? ''));
}

type Counted =
  | 'signOut.unsent'
  | 'post.comments'
  | 'count.workouts'
  | 'count.sets'
  | 'count.people'
  | 'gym.set.reps'
  | 'ready.count'
  | 'groups.waiting'
  | 'challenge.imported'
  | 'challenge.noDistance'
  | 'training.runs'
  | 'companion.next'
  | 'companion.streak'
  | 'companion.colors.from';

export function plural(key: Counted, count: number, values: Record<string, string> = {}): string {
  const form = new Intl.PluralRules(locale).select(count) === 'one' ? 'one' : 'other';
  return t(`${key}.${form}`, { ...values, count });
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

/** "2 hr. ago" for a week, then the date. */
export function formatAgo(ms: number, now = Date.now()): string {
  const minutes = Math.floor((now - ms) / 60_000);
  // The server gives the time, and the clock of a phone is often a little behind it.
  if (minutes < -5 || minutes >= 7 * 24 * 60) return formatTime(ms);
  const ago = new Intl.RelativeTimeFormat(locale, { style: 'short', numeric: 'auto' });
  if (minutes < 1) return ago.format(0, 'second');
  if (minutes < 60) return ago.format(-minutes, 'minute');
  if (minutes < 24 * 60) return ago.format(-Math.floor(minutes / 60), 'hour');
  return ago.format(-Math.floor(minutes / (24 * 60)), 'day');
}

/** A `YYYY-MM-DD` day. It has no time zone. */
export function formatDay(day: string, options: Intl.DateTimeFormatOptions): string {
  return new Intl.DateTimeFormat(locale, { ...options, timeZone: 'UTC' }).format(Date.parse(day));
}

/** 1 is Monday, which 1 January 2024 was. */
export const weekdayName = (day: number): string => formatDay(`2024-01-0${day}`, { weekday: 'long' });

/** The date and time as the clock showed them where the activity was. */
export function formatStart(ms: number, utcOffsetMinutes: number): string {
  const options = { dateStyle: 'medium', timeStyle: 'short', timeZone: 'UTC' } as const;
  return new Intl.DateTimeFormat(locale, options).format(ms + utcOffsetMinutes * 60_000);
}

export function formatNumber(value: number, digits = 0): string {
  return new Intl.NumberFormat(locale, { maximumFractionDigits: digits }).format(value);
}

export function formatFixed(value: number, digits: number): string {
  const options = { minimumFractionDigits: digits, maximumFractionDigits: digits };
  return new Intl.NumberFormat(locale, options).format(value);
}
