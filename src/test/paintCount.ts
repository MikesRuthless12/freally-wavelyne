/**
 * ⛔ **How many times each canvas was drawn on, and the animation frames run by
 * hand** — TASK-679D's idle-paint tests.
 *
 * ▶ jsdom has no 2D context and no layout, so a canvas surface under test
 * paints nothing and every assertion about painting is vacuous. This gives
 * every canvas a context that counts the drawing calls made on it, gives every
 * element a size (`width` × `height`), and holds the animation frames so a test
 * runs them one at a time.
 *
 * ⚠ **What counts as drawing**: any method called on the context except the
 * ones a frame calls to get ready (`setTransform`) or to measure
 * (`measureText`). A frame the gate held back calls none of them.
 */

import { act } from '@testing-library/react';
import { vi } from 'vitest';

/** ⚠ Called by every frame before it decides — not a paint. */
const NOT_DRAWING = new Set<string | symbol>(['setTransform', 'measureText', 'getTransform']);

export interface PaintCount {
  /** Drawing calls on `canvas` since the last [[PaintCount.clear]]. */
  paints(canvas: Element): number;
  /** Drawing calls on every canvas since the last [[PaintCount.clear]]. */
  total(): number;
  /** Forgets every count. */
  clear(): void;
  /** Runs every animation frame asked for, once, at `now`. */
  frame(now?: number): void;
  /** Runs `count` frames. */
  frames(count: number): void;
  /** Puts jsdom back. */
  restore(): void;
}

export function countPaints(width = 800, height = 400): PaintCount {
  const calls = new Map<Element, number>();
  const contexts = new WeakMap<Element, unknown>();
  /** ⚠ One counting context per canvas, made the first time it is asked for. */
  const contextOf = (canvas: HTMLCanvasElement): unknown => {
    let held = contexts.get(canvas);
    if (held === undefined) {
      const store: Record<string | symbol, unknown> = {};
      held = new Proxy(store, {
        get: (target, key) => {
          if (key in target) return target[key];
          if (key === 'measureText') return () => ({ width: 10 });
          if (key === 'getTransform') return () => ({ a: 1, d: 1 });
          if (key === 'createLinearGradient' || key === 'createRadialGradient') {
            return () => ({ addColorStop: () => undefined });
          }
          return () => {
            if (!NOT_DRAWING.has(key)) calls.set(canvas, (calls.get(canvas) ?? 0) + 1);
          };
        },
        set: (target, key, value) => {
          target[key] = value;
          return true;
        },
      });
      contexts.set(canvas, held);
    }
    return held;
  };
  const getContext = vi
    .spyOn(HTMLCanvasElement.prototype, 'getContext')
    .mockImplementation(function (this: HTMLCanvasElement) {
      return contextOf(this) as RenderingContext;
    });
  const sizes = {
    clientWidth: Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'clientWidth'),
    clientHeight: Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'clientHeight'),
  };
  Object.defineProperty(HTMLElement.prototype, 'clientWidth', {
    configurable: true,
    get: () => width,
  });
  Object.defineProperty(HTMLElement.prototype, 'clientHeight', {
    configurable: true,
    get: () => height,
  });
  let pending: FrameRequestCallback[] = [];
  const asked = vi.spyOn(window, 'requestAnimationFrame').mockImplementation((run) => {
    pending.push(run);
    return pending.length;
  });
  const cancelled = vi.spyOn(window, 'cancelAnimationFrame').mockImplementation(() => undefined);

  const count: PaintCount = {
    paints: (canvas) => calls.get(canvas) ?? 0,
    total: () => [...calls.values()].reduce((all, each) => all + each, 0),
    clear: () => {
      calls.clear();
    },
    frame: (now = performance.now()) => {
      const due = pending;
      pending = [];
      act(() => {
        for (const run of due) run(now);
      });
    },
    frames: (many) => {
      for (let at = 0; at < many; at += 1) count.frame();
    },
    restore: () => {
      getContext.mockRestore();
      asked.mockRestore();
      cancelled.mockRestore();
      for (const [name, held] of Object.entries(sizes)) {
        if (held === undefined)
          delete (HTMLElement.prototype as unknown as Record<string, unknown>)[name];
        else Object.defineProperty(HTMLElement.prototype, name, held);
      }
    },
  };
  return count;
}
