/**
 * vitest setup.
 *
 * ⚠ jsdom has no `matchMedia`. Without a stub, anything that asks about
 * `prefers-color-scheme` or `prefers-reduced-motion` throws — and the two
 * things Ronin most needs to test are exactly those two queries.
 */

import '@testing-library/jest-dom/vitest';
import { afterEach, vi } from 'vitest';
import { cleanup } from '@testing-library/react';

/** Media queries the current test wants to report as matching. */
let matching = new Set<string>();

/**
 * Makes `window.matchMedia(query)` report `true` for exactly these queries.
 *
 * Use the full query string, e.g. `'(prefers-color-scheme: light)'`.
 */
export function setMatchingMedia(...queries: string[]): void {
  matching = new Set(queries);
}

Object.defineProperty(window, 'matchMedia', {
  writable: true,
  value: vi.fn((query: string) => ({
    matches: matching.has(query),
    media: query,
    onchange: null,
    addListener: vi.fn(),
    removeListener: vi.fn(),
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
    dispatchEvent: vi.fn(),
  })),
});

afterEach(() => {
  cleanup();
  matching = new Set();
  document.documentElement.removeAttribute('data-theme');
});
