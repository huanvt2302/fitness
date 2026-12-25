import { expect, test } from 'vitest';

import { messages, pickLocale, t, translateKey } from '.';

test('both languages have the same, filled keys', () => {
  expect(Object.keys(messages.vi).sort()).toEqual(Object.keys(messages.en).sort());
  for (const table of Object.values(messages)) {
    for (const text of Object.values(table)) expect(text.trim()).not.toBe('');
  }
});

test('language follows the phone', () => {
  expect(pickLocale(['vi-VN', 'en'])).toBe('vi');
  expect(pickLocale(['fr'])).toBe('en');
  expect(pickLocale([])).toBe('en');
});

test('an unknown key shows a general message', () => {
  expect(translateKey('error.storage', 'vi')).toBe(t('error.storage', 'vi'));
  expect(translateKey('error.new', 'en')).toBe(t('error.internal', 'en'));
});
