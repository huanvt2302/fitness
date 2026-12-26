import type { Sex } from '../../lib/ipc';

const files = import.meta.glob<string>('../../assets/exercises/*/*.webp', {
  eager: true,
  query: '?url',
  import: 'default',
});

/** Women and men in turn, always the same for one exercise. */
const either = (name: string): Sex =>
  [...name].reduce((sum, letter) => sum + letter.charCodeAt(0), 0) % 2 ? 'FEMALE' : 'MALE';

/** Start and end position of a built-in exercise. Own ones have no pictures. */
export function positions(name: string, sex: Sex | null): { start: string; end: string } | undefined {
  const file = (place: 1 | 2) =>
    files[`../../assets/exercises/${(sex ?? either(name)).toLowerCase()}/${name}-${place}.webp`];
  const [start, end] = [file(1), file(2)];
  return start && end ? { start, end } : undefined;
}
