/**
 * vitest setup.
 *
 * ⚠ jsdom has no `matchMedia`, and anything that asks about
 * `prefers-color-scheme` or `prefers-reduced-motion` throws without it — the
 * two queries Wavelyne cares about most.
 *
 * ⚠ **It reports `false` for everything, and that is the whole stub.** An
 * earlier version had a `setMatchingMedia()` helper and a mutable set behind
 * it, and nothing ever called it — so the set was permanently empty, the
 * `afterEach` reset reset nothing, and three exported symbols read as live
 * wiring. A component test that needs a query to match should say so at its own
 * call site, where the reader can see it.
 */

import '@testing-library/jest-dom/vitest';
import { resetFrameClockForTest } from '../lib/frameClock';
import { resetReflowForTest } from '../lib/uiScale';
import { afterEach, vi } from 'vitest';
import { cleanup } from '@testing-library/react';

import { TestResizeObserver, resetResizeObservers } from './resize';

// ⚠ jsdom has no `Path2D`. A canvas painter that keeps its paths between frames (the fleet
// kit's `paintWave`, the arrangement's waveforms) is handed one that remembers what it was made
// of, `d`, for a test to read.
if (typeof globalThis.Path2D === 'undefined') {
  class TestPath2D {
    readonly d: string;
    constructor(made?: string | { readonly d: string }) {
      this.d = typeof made === 'string' ? made : (made?.d ?? '');
    }
    addPath(): void {}
  }
  Object.defineProperty(globalThis, 'Path2D', { writable: true, value: TestPath2D });
}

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

/**
 * ⚠ jsdom has no `ResizeObserver` and no layout to feed one. `TestResizeObserver`
 * is installed rather than a do-nothing stub because a stub that never fires
 * makes every assertion about resizing vacuous — the code under test never
 * runs and the test goes green having exercised nothing.
 */
Object.defineProperty(window, 'ResizeObserver', {
  writable: true,
  value: TestResizeObserver,
});

/**
 * ⚠ jsdom implements no Pointer Events at all.
 *
 * Without this, `fireEvent.pointerDown(el, { button: 0 })` builds a plain
 * `Event` — so `event.button` is `undefined`, every control's "left button
 * only" guard bails, and every drag test passes over a gesture that never
 * started. ⛔ That is the vacuous-test failure mode, not a missing feature: the
 * assertions would have gone green against nothing at all.
 *
 * Pointer **capture** is stubbed for the same reason. The gesture calls it on
 * every press and jsdom throws.
 */
class TestPointerEvent extends MouseEvent {
  readonly pointerId: number;

  constructor(type: string, init: MouseEventInit & { pointerId?: number } = {}) {
    super(type, init);
    this.pointerId = init.pointerId ?? 1;
  }
}

if (typeof window.PointerEvent === 'undefined') {
  Object.defineProperty(window, 'PointerEvent', { writable: true, value: TestPointerEvent });
}
// ⚠ Through an index signature rather than the typed prototype, for two
// reasons that pull the same way: reading `Element.prototype.setPointerCapture`
// directly is an unbound method access the type-aware lint rejects, and an `in`
// guard narrows the prototype to `never` because TypeScript believes the
// property is always there. It is not — that is the whole point of the stub.
const elementPrototype = Element.prototype as unknown as Record<string, unknown>;
if (typeof elementPrototype.setPointerCapture !== 'function') {
  elementPrototype.setPointerCapture = () => undefined;
  elementPrototype.releasePointerCapture = () => undefined;
  elementPrototype.hasPointerCapture = () => true;
}

afterEach(() => {
  cleanup();
  // ⚠ The frame clock is the page's one (`lib/frameClock.ts`): a frame a test left asked for
  // would be the frame the next test waits on, from a display the next test never made.
  resetFrameClockForTest();
  // ⚠ The drag flag lives on `<body>`, which jsdom does not reset between
  // tests — a test that leaves it set makes the next one think a drag is in
  // progress and silently disables reflow.
  resetReflowForTest();
  resetResizeObservers();
  // ⛔ The theme is written to `<html>`, which jsdom does not reset between
  // tests. Without this, a test that switched to light leaves every test after
  // it in light.
  document.documentElement.removeAttribute('data-theme');
});
