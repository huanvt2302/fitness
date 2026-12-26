import { cubicOut } from 'svelte/easing';

/** Settings of a transition. Without time when animations are switched off in Android. */
export const moves = (duration: number) => ({
  duration: matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : duration,
  easing: cubicOut,
});
