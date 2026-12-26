import { readFileSync } from 'node:fs';

import { expect, test } from 'vitest';

const css = readFileSync('src/app.css', 'utf8');
const themes = { light: ':root {', dark: "[data-theme='dark'] {" };

function colors(start: string) {
  const from = css.indexOf(start);
  const block = css.slice(from, css.indexOf('}', from));
  return Object.fromEntries([...block.matchAll(/--([\w-]+): (#\w{6})/g)].map((m) => [m[1], m[2]]));
}

function luminance(hex = '') {
  const [r = 0, g = 0, b = 0] = [1, 3, 5].map((at) => {
    const part = parseInt(hex.slice(at, at + 2), 16) / 255;
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string | undefined, b: string | undefined) {
  const [dark = 0, light = 0] = [luminance(a), luminance(b)].sort((x, y) => x - y);
  return (light + 0.05) / (dark + 0.05);
}

const text = [
  ['ink', 'ground'],
  ['ink', 'surface'],
  ['ink', 'accent-soft'],
  ['muted', 'ground'],
  ['muted', 'surface'],
  ['muted', 'accent-soft'],
  ['ink', 'soft'],
  ['muted', 'soft'],
  ['accent-ink', 'soft'],
  ['on-primary', 'primary'],
  ['ink', 'glow-from'],
  ['ink', 'glow-to'],
  ['muted', 'glow-from'],
  ['muted', 'glow-to'],
  ['accent-ink', 'glow-from'],
  ['accent-ink', 'glow-to'],
  ['on-accent', 'accent'],
  ['accent-ink', 'ground'],
  ['accent-ink', 'surface'],
  ['accent-ink', 'accent-soft'],
  ['on-danger', 'danger'],
  ['danger-ink', 'danger-soft'],
  ['danger-ink', 'ground'],
  ['danger-ink', 'surface'],
];
const borders = [
  ['control', 'ground'],
  ['control', 'surface'],
  ['accent', 'surface'],
  ['accent', 'glow-from'],
  ['accent', 'glow-to'],
  ['primary', 'ground'],
  ['primary', 'surface'],
  ['bar', 'surface'],
  ['bar', 'ground'],
  ['danger', 'ground'],
];

test.each(Object.entries(themes))('%s: text and borders are readable (WCAG AA)', (_, start) => {
  const found = colors(start);
  for (const [a = '', b = ''] of text) {
    expect(contrast(found[a], found[b]), `${a} on ${b}`).toBeGreaterThanOrEqual(4.5);
  }
  for (const [a = '', b = ''] of borders) {
    expect(contrast(found[a], found[b]), `${a} on ${b}`).toBeGreaterThanOrEqual(3);
  }
});
