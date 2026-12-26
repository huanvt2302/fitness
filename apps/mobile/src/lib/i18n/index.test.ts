import { afterEach, expect, test } from 'vitest';

import {
  formatAgo,
  formatTime,
  isMessageKey,
  messages,
  parts,
  pickLocale,
  plural,
  t,
  translateKey,
  useLanguage,
} from '.';
import { describe } from '../errors';
import type { IpcError } from '../ipc';
import { FIELD_ERRORS } from '../ipc/bindings';

afterEach(() => useLanguage('EN'));

test.each(Object.entries(parts))('%s: both languages have the same, filled keys', (_, part) => {
  expect(Object.keys(part.vi).sort()).toEqual(Object.keys(part.en).sort());
  for (const text of [...Object.values(part.en), ...Object.values(part.vi)]) expect(text.trim()).not.toBe('');
});

test('no key is defined in two files', () => {
  const keys = Object.values(parts).flatMap((part) => Object.keys(part.en));
  expect(keys.length).toBe(new Set(keys).size);
});

test('both languages use the same values', () => {
  const values = (text: string) => (text.match(/\{\w+\}/g) ?? []).sort();
  for (const [key, text] of Object.entries(messages.en)) {
    expect(values(messages.vi[key as keyof typeof messages.en]), key).toEqual(values(text));
  }
});

test('language follows the phone', () => {
  expect(pickLocale(['vi-VN', 'en'])).toBe('vi');
  expect(pickLocale(['fr'])).toBe('en');
  expect(pickLocale([])).toBe('en');
});

test('a chosen language is used and named for TalkBack', () => {
  useLanguage('VI');
  expect(t('app.save')).toBe('Lưu');
  expect(document.documentElement.lang).toBe('vi');
  useLanguage('EN');
  expect(t('app.save')).toBe('Save');
  expect(document.documentElement.lang).toBe('en');
});

test('values are inserted as plain text', () => {
  expect(t('person.block.title', { name: '$& {name}' })).toBe('Block $& {name}?');
});

test('counts use the right form', () => {
  expect(plural('post.comments', 1)).toBe('1 comment');
  expect(plural('post.comments', 0)).toBe('0 comments');
});

test('an unknown key shows a general message', () => {
  expect(translateKey('error.storage')).toBe(messages.en['error.storage']);
  expect(translateKey('error.new')).toBe(messages.en['error.internal']);
  expect(translateKey('toString')).toBe(messages.en['error.internal']);
});

test('an unreadable picture has its own text in both languages', () => {
  const error: IpcError = {
    code: 'VALIDATION',
    messageKey: 'error.validation',
    retryable: false,
    fields: [{ field: 'file', reason: 'notAnImage' }],
  };
  expect(describe(error)).toMatch(/cannot be used as a picture/);
  useLanguage('VI');
  expect(describe(error)).toMatch(/Không dùng được tệp này/);
});

/** Pairs without a text of their own, by the reason why the text for the reason is enough. */
const GENERAL = {
  'The screen offers only valid values, so nobody can cause it by hand.':
    'adultConfirmed.required byteSize.empty contentType.unsupported cursor.invalid date.invalid date.outOfRange endDate.invalid fromDate.invalid localTime.invalid mediaId.notReady mediaIds.count newDate.invalid newTime.invalid occurrence.invalid originalDate.invalid plannedMinutes.outOfRange reminderMinutesBefore.outOfRange request.invalid restSeconds.outOfRange sessionType.invalid startDate.invalid toDate.invalid toDate.outOfRange toDate.tooLong utcOffsetMinutes.outOfRange weekdays.invalid distanceM.invalid before.invalid defaultVisibility.invalid groupId.invalid value.outOfRange',
  'It stands beside the one field that it is about.':
    'activeMs.outOfRange avgHeartRateBpm.outOfRange bio.format body.format caption.format daysPerWeek.outOfRange details.format displayName.format displayName.required distanceM.outOfRange endedAt.beforeStart endedAt.outOfRange name.format name.required name.tooLong note.format note.tooLong notes.tooLong place.format place.tooLong sets.limit target.outOfRange targetReps.outOfRange targetSets.outOfRange title.format title.required title.tooLong',
};

test('every error that Rust can name has a text', () => {
  const general = Object.values(GENERAL).flatMap((pairs) => pairs.split(' '));
  const without = FIELD_ERRORS.map(([field, reason]) => `${field}.${reason}`).filter(
    (pair) => !isMessageKey(`field.${pair}`),
  );
  expect(without.sort()).toEqual(general.sort());
});

test('a time is told as how long ago for a week, then as a date', () => {
  const now = Date.UTC(2026, 11, 26, 9);
  const minutes = (count: number) => formatAgo(now - count * 60_000, now);
  expect(minutes(0.5)).toBe('now');
  expect(minutes(5)).toBe('5 min. ago');
  expect(minutes(150)).toBe('2 hr. ago');
  expect(minutes(24 * 60)).toBe('yesterday');
  expect(minutes(6 * 24 * 60)).toBe('6 days ago');
  expect(minutes(7 * 24 * 60)).toBe(formatTime(now - 7 * 24 * 60 * 60_000));
  // The clock of the phone can be behind.
  expect(minutes(-2)).toBe('now');
  expect(minutes(-10)).toBe(formatTime(now + 10 * 60_000));
  useLanguage('VI');
  expect(minutes(150)).toBe('2 giờ trước');
});
