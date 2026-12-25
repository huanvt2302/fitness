import { afterEach, expect, test } from 'vitest';

import { messages, parts, pickLocale, plural, t, translateKey, useLanguage } from '.';
import { describe } from '../errors';
import type { IpcError } from '../ipc';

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
