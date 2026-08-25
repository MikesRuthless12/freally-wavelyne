/**
 * vitest setup.
 *
 * ⚠ jsdom has no `matchMedia`, and anything that asks about
 * `prefers-color-scheme` or `prefers-reduced-motion` throws without it — the
 * two queries Ronin cares about most.
 *
 * ⚠ **It reports `false` for everything, and that is the whole stub.** An
 * earlier version had a `setMatchingMedia()` helper and a mutable set behind
 * it, and nothing ever called it — so the set was permanently empty, the
 * `afterEach` reset reset nothing, and three exported symbols read as live
 * wiring. A component test that needs a query to match should say so at its own
 * call site, where the reader can see it.
 */

import '@testing-library/jest-dom/vitest';
import { afterEach, vi } from 'vitest';
import { cleanup } from '@testing-library/react';

Object.defineProperty(window, 'matchMedia', {
  writable: true,
  value: vi.fn((query: string) => ({
    matches: false,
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
  // ⛔ The theme is written to `<html>`, which jsdom does not reset between
  // tests. Without this, a test that switched to light leaves every test after
  // it in light.
  document.documentElement.removeAttribute('data-theme');
});
