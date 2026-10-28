/**
 * ⛔⛔ **THE SPLASH WINDOW HAS THE FLEET'S CURSOR TOO** — `/code-review`,
 * 2026-10-28.
 *
 * ▶ Only `main.tsx` mounted it, and the splash is its own entry and its own
 * window (`splash.html` → `entry.tsx`), so the first window of every cold start
 * showed the system's arrow — the one cursor the owner's rule says never shows,
 * *"not even for a frame"*. ⚠ The rule is the kit's README's: mounted at the
 * entry, **before the first render**, with the kit's stylesheet.
 *
 * ⚠ **The entry itself is imported and run**, with the kit, its stylesheet and
 * React's root standing in, so the ORDER they are reached in is the assertion —
 * a text search for `mountCursor(` would pass a mount written after the render.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { beforeEach, describe, expect, it, vi } from 'vitest';

import { stripComments } from '../styles/tokens.parse';

const { reached, mountCursor } = vi.hoisted(() => {
  /** Each thing the entry reached, in the order it reached it. */
  const reached: string[] = [];
  return {
    reached,
    mountCursor: vi.fn((_options?: unknown) => {
      reached.push('mount');
      return () => undefined;
    }),
  };
});

vi.mock('../cursor-kit/cursor.js', () => ({ mountCursor }));

vi.mock('../cursor-kit/cursor.css', () => {
  reached.push('stylesheet');
  return {};
});

vi.mock('react-dom/client', () => ({
  createRoot: () => ({
    render: () => {
      reached.push('render');
    },
  }),
}));

// ⚠ The page is not under test, and the real one asks the backend for Reduce.
vi.mock('./Splash', () => ({ Splash: () => null }));

beforeEach(() => {
  document.body.innerHTML = '<div id="splash-root"></div>';
});

describe('the splash entry', () => {
  it('⛔⛔ mounts the cursor, with its stylesheet, before it renders', async () => {
    await import('./entry');

    expect(reached).toEqual(['stylesheet', 'mount', 'render']);
    // ⚠ **The kit's own reduced-motion test, not the application's.** This
    // window never loads `state/motion`; `Splash.tsx` writes the producer's
    // Reduce onto `html[data-motion]`, which is what the kit's default reads.
    expect(mountCursor).toHaveBeenCalledTimes(1);
    expect(mountCursor).toHaveBeenCalledWith();
  });
});

describe('the splash stylesheet', () => {
  /**
   * ⛔⛔ **THE POINTER LANDS ON THE PAGE, SO THE KIT'S CURSOR APPLIES** —
   * `/code-review`, 2026-10-28.
   *
   * ▶ `html, body { pointer-events: none }` left the pointer over no element at
   * all: the cursor came from the document's default — the system's arrow, kit
   * mounted or not — and the kit heard no pointer to draw its ring at. ⚠ Nor did
   * it let a click through: the window takes every click, whatever the page
   * says (`window.css`).
   *
   * ⚠ jsdom applies both stylesheets and inherits `pointer-events`, so the
   * elements the pointer can land on are asked; it does not inherit `cursor`,
   * so the root is asked for the kit's, and the splash's sheet for none of its
   * own.
   */
  it('⛔⛔ the pointer lands on the page, and the kit’s cursor reaches its root', () => {
    const own = readFileSync(join(__dirname, 'window.css'), 'utf8');
    const kit = readFileSync(join(__dirname, '..', 'cursor-kit', 'cursor.css'), 'utf8');
    const sheet = document.createElement('style');
    sheet.textContent = `${kit}\n${own}`;
    document.head.append(sheet);
    // ⚠ What `mountCursor` puts on the root.
    document.documentElement.classList.add('freally-cursor-on');
    document.body.innerHTML =
      '<div id="splash-root"><div class="wavelyne-splash-stage">' +
      '<img class="wavelyne-splash-logo" alt="" /></div></div>';
    const at = (selector: string): Element => {
      const found = document.querySelector(selector);
      if (found === null) throw new Error(`no ${selector}`);
      return found;
    };

    try {
      for (const selector of ['html', 'body', '#splash-root', '.wavelyne-splash-stage']) {
        expect(
          getComputedStyle(at(selector)).pointerEvents,
          `${selector} takes no pointer, so the system's arrow shows over it`,
        ).not.toBe('none');
      }
      expect(getComputedStyle(document.documentElement).cursor).toBe('none');
      // ⚠ The kit's rule has no specificity, so a cursor asked for here beats it.
      expect(stripComments(own), 'the splash asks for a cursor of its own').not.toMatch(
        /(^|[\s;{])cursor\s*:/,
      );
      // ⚠ **And the logo still takes none**: no drag, no image menu on a right
      // click. That is the one thing the root's rule was there for.
      expect(getComputedStyle(at('.wavelyne-splash-logo')).pointerEvents).toBe('none');
    } finally {
      sheet.remove();
      document.documentElement.classList.remove('freally-cursor-on');
    }
  });
});
