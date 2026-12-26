const files = import.meta.glob<string>('../../assets/exercises/*.webp', {
  eager: true,
  query: '?url',
  import: 'default',
});

/** Start and end position of a built-in exercise. Own ones have no pictures. */
export function positions(name: string): { start: string; end: string } | undefined {
  const start = files[`../../assets/exercises/${name}-1.webp`];
  const end = files[`../../assets/exercises/${name}-2.webp`];
  return start && end ? { start, end } : undefined;
}
