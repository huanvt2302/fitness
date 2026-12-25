import '@testing-library/jest-dom/vitest';

// jsdom has no layout. Lists are read further with their button.
class NoObserver {
  observe() {}
  disconnect() {}
}

Object.assign(window, {
  IntersectionObserver: NoObserver,
  scrollTo: () => {},
  matchMedia: () => ({ matches: false, addEventListener: () => {} }),
});
