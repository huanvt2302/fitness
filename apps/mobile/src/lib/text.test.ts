import { afterEach, expect, test } from 'vitest';

import { limitedText } from './text';

afterEach(() => document.documentElement.removeAttribute('style'));

test('very large words grow with the text of the phone up to their limit', () => {
  document.documentElement.style.fontSize = '16px';
  expect(limitedText(60, 66)).toBe('60px');
  // Android shows it one and a half times as large: 66 px.
  document.documentElement.style.fontSize = '24px';
  expect(limitedText(60, 66)).toBe('44px');
});
