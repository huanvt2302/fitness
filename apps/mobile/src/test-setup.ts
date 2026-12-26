import '@testing-library/jest-dom/vitest';

// jsdom has no layout. Lists are read further with their button.
class NoObserver {
  observe() {}
  disconnect() {}
}

Object.assign(window, {
  IntersectionObserver: NoObserver,
  scrollTo: () => {},
  // Without movement, because jsdom has no animations.
  matchMedia: (query: string) => ({ matches: query.includes('reduced-motion'), addEventListener: () => {} }),
});

// The end of a transition without time still sets its last frame.
Element.prototype.animate = () => ({ cancel: () => {} }) as Animation;
