/** Days are `YYYY-MM-DD` and times `HH:MM`, as Rust and the inputs of the page use them. */

const DAY_MS = 86_400_000;
const pad = (value: number) => String(value).padStart(2, '0');

export const today = (): string => localDay(Date.now(), offsetAt(Date.now()));

export const addDays = (day: string, count: number): string =>
  new Date(Date.parse(day) + count * DAY_MS).toISOString().slice(0, 10);

/** 1 is Monday, 7 is Sunday. */
export const weekday = (day: string): number => new Date(day).getUTCDay() || 7;
export const monday = (day: string): string => addDays(day, 1 - weekday(day));
export const firstOfMonth = (day: string): string => `${day.slice(0, 8)}01`;

export function addMonths(day: string, count: number): string {
  const date = new Date(firstOfMonth(day));
  date.setUTCMonth(date.getUTCMonth() + count);
  return date.toISOString().slice(0, 10);
}

/** Minutes east of UTC that the phone's zone has at this moment. */
export const offsetAt = (ms: number): number => -new Date(ms).getTimezoneOffset() || 0;

export const localDay = (ms: number, offset: number): string =>
  new Date(ms + offset * 60_000).toISOString().slice(0, 10);

export function localTime(ms: number, offset: number): string {
  const date = new Date(ms + offset * 60_000);
  return `${pad(date.getUTCHours())}:${pad(date.getUTCMinutes())}`;
}

/** The moment of a local date and time. `offset`: the one of the phone's zone at that moment when left out. */
export function moment(day: string, time: string, offset?: number): { ms: number; offset: number } {
  const ms =
    offset === undefined ? Date.parse(`${day}T${time}`) : Date.parse(`${day}T${time}Z`) - offset * 60_000;
  return { ms, offset: offset ?? offsetAt(ms) };
}
