/**
 * ⛔⛔ **The sheets printed: the same pages, and nothing else of the window** (TASK-396).
 *
 * - the book laid out as paper, one A4 page per page, in the PDF's order: the cover's and the
 *   credits' canvases, then every engraved page as its own `<svg>` (vector on paper);
 * - while the print is up the document is marked printing, and `print.css` hides every other
 *   child of `<body>` on paper — and the holder on screen;
 * - the holder goes when the print is over (`afterprint`), or when the print could not be asked
 *   for — and a print that never answered is cleared by the next.
 *
 * ⚠ Watched failing: without the `afterprint` listener, *goes when the print is over* went red.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { afterEach, beforeEach, describe, expect, it, vi, type MockInstance } from 'vitest';

import type { SheetsBook } from './book';
import { printBook, printHolder, unmountPrint } from './print';

const SVG = (name: string) =>
  `<svg width="600" height="848" viewBox="0 0 600 848" style="width: 600px; height: 848px;"><text x="10" y="20">${name}</text></svg>`;

function book(): SheetsBook {
  // ⚠ jsdom draws on no canvas: a page's context is its canvas and nothing else here.
  const canvas = () =>
    ({ canvas: document.createElement('canvas') }) as unknown as CanvasRenderingContext2D;
  return {
    title: 'Night Drive',
    cover: [canvas(), canvas()],
    credits: [canvas()],
    sheets: [
      { name: 'Piano', pages: [SVG('Piano 1'), SVG('Piano 2')] },
      { name: 'Full score', pages: [SVG('Score 1')] },
    ],
    info: {},
  };
}

afterEach(() => unmountPrint());

describe('⛔⛔ the sheets printed', () => {
  it('lays the book out as paper, in the PDF’s order, and asks for the print', async () => {
    const made = book();
    const print = vi.fn(() => Promise.resolve());
    await printBook(made, print);
    expect(print).toHaveBeenCalledTimes(1);
    const holder = printHolder()!;
    expect(holder.parentElement).toBe(document.body);
    expect(holder.getAttribute('aria-hidden')).toBe('true');
    const pages = [...holder.children];
    expect(pages).toHaveLength(6);
    pages.forEach((page) => expect(page.classList.contains('wavelyne-print-page')).toBe(true));
    // The drawn pages, as drawn: the cover's canvases, then the credits'.
    expect(pages.slice(0, 3).map((page) => page.firstElementChild)).toEqual([
      made.cover[0]!.canvas,
      made.cover[1]!.canvas,
      made.credits[0]!.canvas,
    ]);
    // Then every engraved page as its own SVG, sized by the page, never the screen.
    const svgs = pages.slice(3).map((page) => page.firstElementChild!);
    expect(svgs.map((svg) => svg.textContent)).toEqual(['Piano 1', 'Piano 2', 'Score 1']);
    for (const svg of svgs) {
      expect(svg.namespaceURI).toBe('http://www.w3.org/2000/svg');
      expect(svg.getAttribute('viewBox')).toBe('0 0 600 848');
      expect(svg.hasAttribute('width') || svg.hasAttribute('style')).toBe(false);
    }
    expect(document.documentElement.classList.contains('wavelyne-printing')).toBe(true);
  });

  it('⛔ hides the rest of the window on paper, and the holder on screen (print.css)', () => {
    const css = readFileSync(join(__dirname, 'print.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
    // On screen, never.
    expect(css).toMatch(/^\.wavelyne-print-sheets\s*\{\s*display:\s*none;\s*\}/m);
    const print = css.slice(css.indexOf('@media print'));
    expect(print).toMatch(/@page\s*\{[^}]*size:\s*A4 portrait;[^}]*margin:\s*0;/);
    expect(print).toMatch(
      /html\.wavelyne-printing body > :not\(\.wavelyne-print-sheets\)\s*\{\s*display:\s*none !important;/,
    );
    expect(print).toMatch(/overflow:\s*visible !important;/);
    expect(print).toMatch(/break-after:\s*page;/);
  });

  it('goes when the print is over', async () => {
    await printBook(book(), () => Promise.resolve());
    expect(printHolder()).not.toBeNull();
    window.dispatchEvent(new Event('afterprint'));
    expect(printHolder()).toBeNull();
    expect(document.querySelector('.wavelyne-print-sheets')).toBeNull();
    expect(document.documentElement.classList.contains('wavelyne-printing')).toBe(false);
  });

  it('goes when the print could not be asked for, and says why', async () => {
    await expect(
      printBook(book(), () => Promise.reject(new Error('no print here'))),
    ).rejects.toThrow('no print here');
    expect(printHolder()).toBeNull();
    expect(document.documentElement.classList.contains('wavelyne-printing')).toBe(false);
  });

  it('a print that never answered is cleared by the next: one holder at a time', async () => {
    await printBook(book(), () => Promise.resolve());
    await printBook(book(), () => Promise.resolve());
    expect(document.querySelectorAll('.wavelyne-print-sheets')).toHaveLength(1);
  });
});

/**
 * ⛔⛔ **398.2 T2 — ON WEBKIT THE BOOK STAYED MOUNTED.** The native print of WKWebView and
 * WebKitGTK may never send `afterprint`, so every canvas and SVG of the book stayed in the page
 * until the next print. ⚠ Watched failing: the holder outlived the print media ending and the
 * window's focus coming back.
 */
describe('⛔⛔ the book goes on WebKit too, whichever sign comes first', () => {
  /** A stand-in for `matchMedia('print')`: jsdom has none that answers. */
  let media: EventTarget & { matches: boolean; media: string };
  let asked: MockInstance<(query: string) => MediaQueryList>;

  beforeEach(() => {
    media = Object.assign(new EventTarget(), { matches: false, media: 'print' });
    asked = vi.spyOn(window, 'matchMedia').mockImplementation((query: string) => {
      expect(query).toBe('print');
      return media as unknown as MediaQueryList;
    });
  });
  afterEach(() => {
    asked.mockRestore();
  });

  /** The print media switched on or off, as an engine says it. */
  const printing = (on: boolean) => {
    media.matches = on;
    media.dispatchEvent(Object.assign(new Event('change'), { matches: on }));
  };

  it('goes when the print media ends', async () => {
    await printBook(book(), () => Promise.resolve());
    printing(true);
    expect(printHolder(), 'gone while the pages were being laid out').not.toBeNull();
    printing(false);
    expect(printHolder()).toBeNull();
    expect(document.querySelector('.wavelyne-print-sheets')).toBeNull();
    expect(document.documentElement.classList.contains('wavelyne-printing')).toBe(false);
  });

  it('goes when the window has its focus back after the print dialog', async () => {
    await printBook(book(), () => Promise.resolve());
    window.dispatchEvent(new Event('blur'));
    expect(printHolder()).not.toBeNull();
    window.dispatchEvent(new Event('focus'));
    expect(printHolder()).toBeNull();
    expect(document.documentElement.classList.contains('wavelyne-printing')).toBe(false);
  });

  it('⚠ stays while the print media is still on, focus or not', async () => {
    await printBook(book(), () => Promise.resolve());
    printing(true);
    window.dispatchEvent(new Event('blur'));
    window.dispatchEvent(new Event('focus'));
    expect(printHolder(), 'gone in the middle of the print').not.toBeNull();
    printing(false);
    expect(printHolder()).toBeNull();
  });

  it('⚠ a focus with no blur after the print was asked leaves it be', async () => {
    await printBook(book(), () => Promise.resolve());
    window.dispatchEvent(new Event('focus'));
    expect(printHolder()).not.toBeNull();
  });

  it('⛔ never two holders, and the last print’s signs touch nothing of the next', async () => {
    await printBook(book(), () => Promise.resolve());
    const first = printHolder();
    await printBook(book(), () => Promise.resolve());
    expect(document.querySelectorAll('.wavelyne-print-sheets')).toHaveLength(1);
    expect(first?.isConnected).toBe(false);
    // The first print's listeners went with it: one blur and one focus end the second only once.
    window.dispatchEvent(new Event('blur'));
    window.dispatchEvent(new Event('focus'));
    expect(printHolder()).toBeNull();
    window.dispatchEvent(new Event('afterprint'));
    expect(document.querySelectorAll('.wavelyne-print-sheets')).toHaveLength(0);
  });
});
