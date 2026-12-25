import { expect, test } from 'vitest';

import { addDays, addMonths, localDay, localTime, moment, monday, weekday } from './dates';

test('weeks begin on Monday, across months and years', () => {
  expect(monday('2027-01-01')).toBe('2026-12-28');
  expect(weekday('2027-01-03')).toBe(7);
  expect(addDays('2028-02-28', 2)).toBe('2028-03-01');
  expect(addMonths('2027-01-31', 1)).toBe('2027-02-01');
  expect(addMonths('2027-01-15', -1)).toBe('2026-12-01');
});

test('a stored offset gives the local date and time back', () => {
  const { ms } = moment('2027-01-04', '23:30', 420);
  expect(new Date(ms).toISOString()).toBe('2027-01-04T16:30:00.000Z');
  expect([localDay(ms, 420), localTime(ms, 420)]).toEqual(['2027-01-04', '23:30']);
});
